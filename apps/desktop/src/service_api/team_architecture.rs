//! The architecture of a team workspace is shared with it (OrdinDesktop.md DSK-RG-18, DSK-RG-19): its
//! register is connected to the workspace's own repository, or taken from there, and kept in step with the
//! schedule of the workspace, all in the background.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ordin_journal::{EventSink, JournalEvent};
use ordin_register::{Need, Register, RegisterError, RegisterSummary};
use ordin_team_knowledge::{RegisterSync, TeamKnowledgeStatus, TeamWorkspaceState};
use ordin_types::domain::register::{FolderPlace, RegisterAt};
use ordin_types::domain::TeamAccess;
use ordin_types::{RegisterId, WorkspaceId};
use ordin_workspaces::WorkspaceListFilter;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::DesktopServiceApi;

/// How long a workspace waits after a failure, and how often all are looked at without a change.
const AGAIN_AFTER: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub(super) struct TeamArchitecture {
    look: Arc<Notify>,
    /// The workspaces whose architecture could not be connected, and when that was last tried.
    failed: Mutex<HashMap<WorkspaceId, Instant>>,
    schedule: Arc<Mutex<Schedule>>,
}

/// When each register was last kept in step, and when it last changed here.
#[derive(Default)]
struct Schedule {
    last: HashMap<RegisterId, Instant>,
    changed: HashMap<RegisterId, Instant>,
    /// The workspaces the person asked it for.
    now: HashSet<WorkspaceId>,
}

/// What is to be done for a register at this moment.
enum Turn {
    Wait(Instant),
    /// With or without the changes made here: while the person is at work, those wait.
    Run {
        send: bool,
    },
}

/// A register that is kept in step, with the workspace whose schedule and approval it follows.
struct InStep {
    workspace: WorkspaceId,
    register: Register,
    sync: RegisterSync,
}

fn locked<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TeamArchitecture {
    fn failed(&self) -> std::sync::MutexGuard<'_, HashMap<WorkspaceId, Instant>> {
        locked(&self.failed)
    }

    pub(super) fn look_again(&self) {
        self.look.notify_one();
    }

    /// **Sync with the team now**, for the architecture.
    pub(super) fn sync_now(&self, workspace: WorkspaceId) {
        locked(&self.schedule).now.insert(workspace);
        self.look_again();
    }
}

/// Wakes the step when a workspace, or a register, has changed.
struct Changes(Arc<Notify>, Arc<Mutex<Schedule>>);

#[async_trait::async_trait]
impl EventSink for Changes {
    fn name(&self) -> &'static str {
        "team_architecture"
    }
    async fn deliver(&self, event: &JournalEvent) {
        match event.kind.as_str() {
            "register_changed" => {
                let id = event.data["register_id"].as_str();
                if let Some(id) = id.and_then(|id| RegisterId::parse(id).ok()) {
                    locked(&self.1).changed.insert(id, Instant::now());
                }
            }
            "workspace_changed" | "register_workspace_set" => {}
            _ => return,
        }
        self.0.notify_one();
    }
    async fn lagged(&self, _next_seq: u64) {
        self.0.notify_one();
    }
}

/// The place the team's register has, when that is in the workspace's own repository.
fn own_place(status: &TeamKnowledgeStatus) -> Option<&FolderPlace> {
    let binding = status.binding.as_ref()?;
    let team = status.team_workspace.as_ref()?;
    let place = &team.register.as_ref()?.place;
    let own = place.host.eq_ignore_ascii_case(&binding.host)
        && place.repository.eq_ignore_ascii_case(&binding.repository);
    (own && team.state == TeamWorkspaceState::Team).then_some(place)
}

impl DesktopServiceApi {
    /// Runs until `shutdown` is cancelled.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
    pub(crate) async fn keep_architectures_shared(self: Arc<Self>, shutdown: CancellationToken) {
        let look = self.architecture.look.clone();
        if let Some(journal) = &self.modules.journal {
            let schedule = self.architecture.schedule.clone();
            journal.subscribe(Arc::new(Changes(look.clone(), schedule)));
        }
        loop {
            let next = tokio::select! {
                () = shutdown.cancelled() => return,
                next = self.share_and_keep_in_step() => next,
            };
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = look.notified() => {}
                () = tokio::time::sleep_until(next.into()) => {}
            }
        }
    }

    /// One round; answers when the next is due.
    pub(super) async fn share_and_keep_in_step(&self) -> Instant {
        self.share_architectures().await;
        self.keep_architectures_in_step().await
    }

    /// Gets and sends for each register whose turn it is.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-19
    async fn keep_architectures_in_step(&self) -> Instant {
        let mut next = Instant::now() + AGAIN_AFTER;
        for one in self.architectures_in_step().await {
            let send = match self.turn(&one).await {
                Turn::Wait(until) => {
                    next = next.min(until);
                    continue;
                }
                Turn::Run { send } => send,
            };
            let began = Instant::now();
            let standing = one.sync.standing.filter(|_| send);
            if let Err(error) = one.register.keep_in_step(standing).await {
                tracing::info!(target: "ordin::desktop", workspace_id = %one.workspace, code = error.code(), "register.not_in_step");
            }
            let id = one.register.id();
            let mut schedule = locked(&self.architecture.schedule);
            schedule.last.insert(id, Instant::now());
            next = next.min(began + one.sync.timing.cycle);
            match schedule.changed.get(&id).copied() {
                // What failed or waits goes with a later cycle; a change made meanwhile has a time of its own.
                Some(at) if send && at <= began => {
                    schedule.changed.remove(&id);
                }
                Some(at) => next = next.min(at + one.sync.timing.share_after),
                None => {}
            }
        }
        next
    }

    async fn turn(&self, one: &InStep) -> Turn {
        let id = one.register.id();
        let (asked, last, changed) = {
            let mut schedule = locked(&self.architecture.schedule);
            let asked = schedule.now.remove(&one.workspace);
            let last = schedule.last.get(&id).copied();
            (asked, last, schedule.changed.get(&id).copied())
        };
        let now = Instant::now();
        let cycle = last.map(|at| at + one.sync.timing.cycle);
        let quiet = changed.map(|at| at + one.sync.timing.share_after);
        let rests = quiet.is_none_or(|at| at <= now);
        if asked || cycle.is_none_or(|at| at <= now) {
            return Turn::Run {
                send: asked || rests,
            };
        }
        if quiet.is_some() && rests {
            // Its own gets and sends change the register too, and leave nothing to send.
            let status = one.register.status().await;
            if status.is_ok_and(|status| status.changes > 0) {
                return Turn::Run { send: true };
            }
            locked(&self.architecture.schedule).changed.remove(&id);
        }
        let cycle = cycle.unwrap_or(now);
        Turn::Wait(
            quiet
                .filter(|at| *at > now)
                .map_or(cycle, |at| at.min(cycle)),
        )
    }

    /// The changes that wait to be sent, without those that could not be.
    async fn unsent(&self, register: &Register) -> u32 {
        match register.status().await {
            Ok(status) => {
                let held = status.shared.map_or(0, |s| s.held);
                status.changes.saturating_sub(held)
            }
            Err(_) => 0,
        }
    }

    /// The registers that team workspaces keep in their own repositories, unless syncing is paused.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-19
    async fn architectures_in_step(&self) -> Vec<InStep> {
        let (Some(workspaces), Some(team), Some(registers)) = (
            &self.modules.workspaces,
            &self.modules.team_knowledge,
            &self.modules.register,
        ) else {
            return Vec::new();
        };
        let list = workspaces.list(WorkspaceListFilter::NotInBin).await;
        let mut found: Vec<InStep> = Vec::new();
        for workspace in list.unwrap_or_default().iter().map(|w| w.id) {
            if !registers.enabled_in(workspace) {
                continue;
            }
            let Ok(Some(sync)) = team.register_sync(workspace).await else {
                continue;
            };
            let Ok(status) = team.status(workspace).await else {
                continue;
            };
            let Some(place) = own_place(&status) else {
                continue;
            };
            if !self.uses_register_at(workspace, place).await {
                continue;
            }
            let at = RegisterAt::Main {
                workspace_id: workspace,
            };
            let Ok(register) = registers.at(at, Need::SetUp).await else {
                continue;
            };
            if found.iter().all(|f| f.register.id() != register.id()) {
                found.push(InStep {
                    workspace,
                    register,
                    sync,
                });
            }
        }
        // Until syncing is approved, what others changed comes, and nothing goes by itself.
        let both = found.iter().filter(|f| !f.sync.waits_for_approval);
        let ids = both.map(|f| f.register.id()).collect();
        registers.set_in_step(&ids);
        found
    }

    /// Sends what waits before the program ends; the caller bounds the time.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-19
    pub(crate) async fn send_architectures_before_quit(&self) {
        for one in self.architectures_in_step().await {
            if one.sync.standing.is_some() && self.unsent(&one.register).await > 0 {
                if let Err(error) = one.register.keep_in_step(one.sync.standing).await {
                    tracing::info!(target: "ordin::desktop", workspace_id = %one.workspace, code = error.code(), "register.not_in_step");
                }
            }
        }
    }

    /// The team's register, when Ordin takes it into the workspace by itself: it is in the workspace's own
    /// repository, was not declined, and the workspace uses none.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-19
    async fn architecture_to_take(&self, status: &TeamKnowledgeStatus) -> Option<FolderPlace> {
        let place = own_place(status)?;
        if !status.team_workspace.as_ref()?.register_offered {
            return None;
        }
        let registers = self.modules.register.as_ref()?;
        let used = registers.workspace(status.workspace_id).await.ok()?;
        used.main.is_none().then(|| place.clone())
    }

    pub(super) async fn architecture_comes(&self, status: &TeamKnowledgeStatus) -> bool {
        let workspace = status.workspace_id;
        let failed = self.architecture.failed().contains_key(&workspace);
        !failed && self.architecture_to_take(status).await.is_some()
    }

    /// Connects or takes the architecture of each team workspace where that is still to be done.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
    pub(super) async fn share_architectures(&self) {
        let (Some(workspaces), Some(team)) =
            (&self.modules.workspaces, &self.modules.team_knowledge)
        else {
            return;
        };
        let Ok(list) = workspaces.list(WorkspaceListFilter::NotInBin).await else {
            return;
        };
        for workspace in list.iter().map(|w| w.id) {
            let Ok(status) = team.status(workspace).await else {
                continue;
            };
            let share = self.architecture_to_share(&status).await;
            let take = self.architecture_to_take(&status).await;
            if share.is_none() && take.is_none() {
                self.architecture.failed().remove(&workspace);
                continue;
            }
            let tried = self.architecture.failed().get(&workspace).copied();
            if tried.is_some_and(|at| at.elapsed() < AGAIN_AFTER) {
                continue;
            }
            let done = match (share, take) {
                (Some((address, register)), _) => self
                    .share_architecture(workspace, &address, &register)
                    .await
                    .map_err(|e| e.code().to_owned()),
                (None, Some(place)) => self
                    .open_register_at(workspace, place)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.code),
                (None, None) => Ok(()),
            };
            match done {
                Ok(()) => {
                    self.architecture.failed().remove(&workspace);
                }
                Err(code) => {
                    tracing::warn!(target: "ordin::desktop", workspace_id = %workspace, code, "register.not_shared_with_team");
                    self.architecture.failed().insert(workspace, Instant::now());
                }
            }
            // The open screens read again; a failure that lasts is told once.
            if tried.is_none() || !self.architecture.failed().contains_key(&workspace) {
                self.tell_users_of(RegisterAt::Main {
                    workspace_id: workspace,
                })
                .await;
            }
        }
    }

    async fn share_architecture(
        &self,
        workspace: WorkspaceId,
        address: &str,
        summary: &RegisterSummary,
    ) -> Result<(), RegisterError> {
        let registers = self.modules.register.as_ref();
        let registers = registers.ok_or(RegisterError::RegisterUnknown)?;
        let at = RegisterAt::Named {
            register: summary.id,
        };
        let register = registers.at(at, Need::SetUp).await?;
        let status = register.connect_folder(address).await?;
        if let Some(shared) = status.shared {
            let named = (shared.place, summary.name.clone());
            self.name_in_team(workspace, Some(named)).await;
        }
        Ok(())
    }

    /// The address and the register, when Ordin shares the architecture of the workspace by itself: the
    /// team has none, this person can write, and nobody else's work here would go with it.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
    async fn architecture_to_share(
        &self,
        status: &TeamKnowledgeStatus,
    ) -> Option<(String, RegisterSummary)> {
        let workspace_id = status.workspace_id;
        let team = status.team_workspace.as_ref()?;
        let binding = status.binding.as_ref()?;
        if team.state != TeamWorkspaceState::Team
            || team.register.is_some()
            || team.register_stopped
            || binding.access != TeamAccess::ReadWrite
            || !self.modules.register.as_ref()?.enabled_in(workspace_id)
        {
            return None;
        }
        let summary = self.summary_at(RegisterAt::Main { workspace_id }).await;
        let summary = summary.ok()?;
        let alone = summary.main_of == [workspace_id];
        if !alone || summary.shared.is_some() || summary.team.is_some() {
            return None;
        }
        let address = format!("https://{}/{}", binding.host, binding.repository);
        Some((address, summary))
    }

    /// Whether that is under way; not once it has failed, so that the person is asked.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
    pub(super) async fn architecture_waits(&self, status: &TeamKnowledgeStatus) -> bool {
        let failed = self
            .architecture
            .failed()
            .contains_key(&status.workspace_id);
        !failed && self.architecture_to_share(status).await.is_some()
    }
}
