//! The functions a workspace shows, in the program (OrdinDesktop.md DSK-FN-1, DSK-FN-2): the first value
//! of workspaces that existed before the choice, what follows a change, and what is still in use.

use std::sync::Arc;

#[cfg(feature = "minutes")]
use ordin_journal::Journal;
use ordin_mcp_front::{ServerName, ToolRegistry};
#[cfg(any(feature = "minutes", feature = "register"))]
use ordin_types::CodedError;
use ordin_types::WorkspaceId;
use ordin_workspaces::{WorkspaceFunction, WorkspaceService};

const LOG: &str = "ordin::desktop";

/// The functions this build answers, in their order.
// spec: ordin-desktop/components/ServiceApi#SVC-FN-1
pub(crate) fn answered() -> impl Iterator<Item = WorkspaceFunction> {
    WorkspaceFunction::ALL.into_iter().filter(|function| {
        crate::groups::switch_on(match function {
            // spec: ordin-desktop/components/ServiceApi#SVC-FN-3
            // Every build has them.
            WorkspaceFunction::Agents
            | WorkspaceFunction::Dashboards
            | WorkspaceFunction::Knowledge => return true,
            WorkspaceFunction::Architecture => "register",
            WorkspaceFunction::Minutes => "minutes",
            WorkspaceFunction::Email => "mail",
            WorkspaceFunction::Telegram => "telegram",
            WorkspaceFunction::Slack => "slack",
        })
    })
}

/// The first register of a workspace has its name, unless its team offers one.
// spec: ordin-desktop/components/OrdinDesktop#DSK-RG-17
#[cfg(feature = "register")]
pub(crate) struct FirstRegister {
    pub workspaces: Arc<WorkspaceService>,
    #[cfg(feature = "team-knowledge")]
    pub team: Option<Arc<ordin_team_knowledge::TeamKnowledgeService>>,
}

#[cfg(feature = "register")]
#[async_trait::async_trait]
impl ordin_register::FirstRegisterName for FirstRegister {
    async fn first_register_name(&self, workspace: WorkspaceId) -> Option<String> {
        #[cfg(feature = "team-knowledge")]
        if let Some(team) = &self.team {
            let status = team.status(workspace).await.ok();
            if status
                .and_then(|s| s.team_workspace)
                .is_some_and(|t| t.register_offered)
            {
                return None;
            }
        }
        Some(self.workspaces.get(workspace).await.ok()?.name)
    }
}

/// The services that say whether a function is in use, and that follow a change.
#[derive(Clone)]
pub(crate) struct Functions {
    pub workspaces: Arc<WorkspaceService>,
    pub tools: Option<Arc<dyn ToolRegistry>>,
    #[cfg(feature = "register")]
    pub register: Option<ordin_register::RegisterService>,
    #[cfg(feature = "minutes")]
    pub minutes: Option<Arc<ordin_minutes::MinutesService>>,
    #[cfg(feature = "minutes")]
    pub journal: Option<Arc<Journal>>,
}

impl Functions {
    /// DSK-FN-1: decides the workspaces that have no first value, then gives the Register Service the value
    /// of every workspace. `register_on` is the switch of before, `register.enabled`.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-FN-1
    pub async fn start(&self, register_on: Option<bool>) {
        match self.workspaces.undecided_functions().await {
            Ok(undecided) => {
                for workspace in undecided {
                    if let Err(code) = self.decide(workspace, register_on).await {
                        tracing::warn!(target: LOG, code, "functions.first_value_unknown");
                    }
                }
            }
            Err(error) => {
                tracing::warn!(target: LOG, code = error.code(), "functions.first_value_unknown");
            }
        }
        self.give_register().await;
    }

    async fn decide(
        &self,
        workspace: WorkspaceId,
        register_on: Option<bool>,
    ) -> Result<(), &'static str> {
        let mut shown = Vec::new();
        for function in WorkspaceFunction::ALL {
            if self.used_before(workspace, function, register_on).await? {
                shown.push(function);
            }
        }
        self.workspaces
            .decide_functions(workspace, &shown)
            .await
            .map_err(|e| e.code())
    }

    async fn used_before(
        &self,
        workspace: WorkspaceId,
        function: WorkspaceFunction,
        register_on: Option<bool>,
    ) -> Result<bool, &'static str> {
        match function {
            #[cfg(feature = "register")]
            WorkspaceFunction::Architecture => match &self.register {
                Some(register) if register_on != Some(false) => {
                    let used = register.workspace(workspace).await;
                    Ok(used.map_err(|e| e.code())?.main.is_some())
                }
                _ => Ok(false),
            },
            #[cfg(feature = "minutes")]
            WorkspaceFunction::Minutes => {
                let kept = match &self.journal {
                    Some(journal) => {
                        let page = journal.list_minutes(workspace, None).await;
                        !page.map_err(|e| e.code())?.items.is_empty()
                    }
                    None => false,
                };
                // The jobs are read back later in the start; a recording on disk is what they are made of.
                Ok(kept
                    || self
                        .minutes
                        .as_ref()
                        .is_some_and(|m| m.has_recordings(workspace)))
            }
            _ => {
                let _ = register_on;
                self.in_use(workspace, function).await
            }
        }
    }

    /// Whether the function works in the workspace now, so that it cannot be hidden.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-FN-2
    pub async fn in_use(
        &self,
        workspace: WorkspaceId,
        function: WorkspaceFunction,
    ) -> Result<bool, &'static str> {
        match function {
            // spec: ordin-desktop/components/OrdinDesktop#DSK-FN-3
            // Hiding them takes their rows away and ends nothing.
            WorkspaceFunction::Agents
            | WorkspaceFunction::Architecture
            | WorkspaceFunction::Dashboards
            | WorkspaceFunction::Knowledge => Ok(false),
            #[cfg(feature = "minutes")]
            WorkspaceFunction::Minutes => {
                let Some(minutes) = &self.minutes else {
                    return Ok(false);
                };
                let jobs = minutes.jobs(workspace).await.map_err(|e| e.code())?;
                Ok(minutes.records_in(workspace) || jobs.iter().any(|j| !j.state.finished()))
            }
            #[cfg(not(feature = "minutes"))]
            WorkspaceFunction::Minutes => Ok(false),
            WorkspaceFunction::Email => {
                let links = self.workspaces.email_links(workspace).await;
                Ok(!links.map_err(|e| e.code())?.is_empty())
            }
            // The desktop does not hold the chats linked to a workspace. An agent that may use one says that
            // there is one.
            WorkspaceFunction::Telegram => {
                let grants = self.workspaces.telegram_grants(workspace).await;
                Ok(!grants.map_err(|e| e.code())?.is_empty())
            }
            WorkspaceFunction::Slack => {
                let grants = self.workspaces.slack_grants(workspace).await;
                Ok(!grants.map_err(|e| e.code())?.is_empty())
            }
        }
    }

    /// Has the open sessions offered the tools of `function` again.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-FN-2
    pub async fn follow(&self, workspace: WorkspaceId, function: WorkspaceFunction, on: bool) {
        let server = match function {
            #[cfg(feature = "register")]
            WorkspaceFunction::Architecture => {
                self.switch_register(workspace, on).await;
                if on {
                    self.first_register(workspace).await;
                }
                "register"
            }
            WorkspaceFunction::Minutes => "ordin",
            _ => return,
        };
        let _ = (workspace, on);
        self.offer_again(server);
    }

    fn offer_again(&self, server: &str) {
        if let (Some(tools), Ok(server)) = (&self.tools, ServerName::new(server)) {
            tools.tools_changed(&server);
        }
    }

    /// A failure to withdraw a card is logged: the register is off in the workspace all the same.
    // spec: ordin-desktop/components/RegisterService#RGS-SW-6
    #[cfg(feature = "register")]
    async fn switch_register(&self, workspace: WorkspaceId, on: bool) {
        let Some(register) = &self.register else {
            return;
        };
        if let Err(error) = register.set_enabled_in(workspace, on).await {
            tracing::warn!(target: LOG, code = error.code(), "register.switch_failed");
        }
    }

    /// Architecture is ready to be used once it is shown. Without a register the page of SM-RG-32 asks.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-17
    #[cfg(feature = "register")]
    async fn first_register(&self, workspace: WorkspaceId) {
        let Some(register) = &self.register else {
            return;
        };
        match register.make_first(workspace).await {
            Ok(_) | Err(ordin_register::RegisterError::NoRegister) => {}
            Err(error) => {
                tracing::warn!(target: LOG, code = error.code(), "register.first_not_made");
            }
        }
    }

    #[cfg(feature = "register")]
    async fn give_register(&self) {
        let all = [
            ordin_workspaces::WorkspaceListFilter::NotInBin,
            ordin_workspaces::WorkspaceListFilter::InBin,
        ];
        for filter in all {
            let listed = match self.workspaces.list(filter).await {
                Ok(listed) => listed,
                Err(error) => {
                    tracing::warn!(target: LOG, code = error.code(), "register.switch_failed");
                    continue;
                }
            };
            for workspace in listed {
                let shown = self.workspaces.functions(workspace.id).await;
                if shown.is_ok_and(|f| f.contains(&WorkspaceFunction::Architecture)) {
                    self.switch_register(workspace.id, true).await;
                }
            }
        }
        self.offer_again("register");
    }

    #[cfg(not(feature = "register"))]
    async fn give_register(&self) {}
}
