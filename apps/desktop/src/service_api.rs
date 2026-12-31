//! `DesktopServiceApi` (row 3.48) and `DesktopErrorSentences` (OrdinDesktop.md *Commands this program
//! answers itself*, *Internal Logic* step 5, DSK-UP-7).
//!
//! The trait has one method per catalogue row (`ordin_service_api::for_each_command!`); the methods
//! are generated here, and each one's body comes from [`answer!`]: a row written by hand is named
//! there, a row delegated as the catalogue states is an arm of `delegate!` (`service_api_rows.rs`),
//! and every other row answers `SVC_NOT_IN_THIS_VERSION`. A command of a group absent
//! from [`crate::groups::groups`] is refused by the Service API before it reaches this program, so
//! that answer is reached only by a row whose owning module this program does not answer yet.
//!
//! A module's restated input and result types (ServiceApi.md SA-RECON-02) have the owner's serde form,
//! so a delegation passes them through [`restate`].
//
// The program's own rows answered here over the window shell ([`Shell`]): `app.quit`,
// `app.pick_folder`, `settings.get` and `settings.change` of `preferences.json` ([`Preferences`]),
// `files.save_export`, `app.open_slack_link` and `app.open_web_page`. The four rows of memory's models
// (`app.memory_models`, `app.download_memory_models`, `app.stop_memory_models_download`,
// `app.decline_memory_models`) are answered over `crate::memory_models` (DSK-MD-12).
// `app.agent_settings` and `app.change_agent_setting` are answered over `preferences.json` and
// `crate::agent_settings` (DSK-AGM-1). `dashboards.export` and `dashboards.add_to_presentation` are
// answered in `service_api/dashboards.rs` over the Journal and `crate::dashboard_export` (DSK-DBX-1).
// `knowledge.export` is answered in `service_api/knowledge_export.rs` over the Knowledge Service's
// `get_page` and `crate::dashboard_export::render_page` (DSK-KEX-1).
//
// `settings.get` and `settings.change` (DSK-REC-37): `notifications`, `display` and `about` from
// `preferences.json`; every other section answers no settings, and any other key is refused with
// `SVC_INPUT_INVALID` (DSK-REC-48: the refusal carries no `at` in R1).
//
// `files.read_version`, `files.download`, `files.save_copy`, `diagnostics.support_export` and
// `workspaces.tree` are answered in `service_api_screens.rs` (DSK-REC-40 to DSK-REC-43).
//
// Rows not answered yet, each refused with `SVC_NOT_IN_THIS_VERSION` (never a stand-in answer); the
// reason of each is ServiceApi.md SVC-R1-3 (decisions D-1 to D-5):
// - `identity.relay_sign_in` and `identity.complete_relayed_sign_in`: they wait for the build with
//   a paired server (ServiceApi.md SVC-R1-4).
//
// `agents.installed_files`, `agents.part_page`, `checker.check_installed` and
// `checker.check_library_item` are answered in `service_api_owners.rs` (SVC-R1-2); the other rows
// of SVC-R1-1 are arms of `delegate!`.

use std::sync::Arc;

use ordin_approval::{ApprovalService, PressOrigin};
use ordin_brand::Brand;
use ordin_catalogue::CatalogueService;
use ordin_checker::Checker;
use ordin_confluence::ConfluenceAdapter;
use ordin_craft_toolkit::CraftToolkit;
use ordin_crew_orchestrator::CrewOrchestrator;
use ordin_files::FileService;
use ordin_home_search::HomeSearch;
use ordin_host::OrdinHost;
use ordin_identity::IdentityService;
use ordin_journal::Journal;
use ordin_knowledge::KnowledgeService;
use ordin_localisation::{Localisation, MessageArgs};
use ordin_memory_service::{MemoryPlace, MemoryService};
use ordin_organisation_profile::OrganisationProfileService;
use ordin_package_catalogue::PackageCatalogue;
use ordin_package_inspector::PackageInspector;
use ordin_projects::ProjectService;
use ordin_push::PushService;
use ordin_server_connector::ServerConnector;
use ordin_service_api::commands::{BackendProfile, ServiceHello};
use ordin_service_api::{
    CallContext, CallOrigin, ErrorSentences, ServiceApi, ServiceApiVersion, ServiceError,
};
use ordin_session_supervisor::SessionSupervisor;
use ordin_setup::{SetupAssistant, UrlOpener};
use ordin_types::{BackendId, CodedError, RepairAction, ScopeId, WorkspaceId};
use ordin_usage_planner::UsagePlanner;
use ordin_workspaces::WorkspaceService;
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::{DIALOG_CANCELLED, LINK_REFUSED, PICKER_UNAVAILABLE, SAVE_COPY_FAILED};
use crate::prefs::Preferences;
use crate::shell::{QuitTrigger, Shell};

/// The own folder's knowledge folder (FileService.md FS-FO-4), which holds no groups (SVC-GR-6).
const KNOWLEDGE_FOLDER: &str = "knowledge";

/// The code of a row whose owning module this program does not answer.
pub const NOT_IN_THIS_VERSION: &str = "SVC_NOT_IN_THIS_VERSION";
/// A restated value whose form differs from its owner's.
const INTERNAL: &str = "SVC_INTERNAL";
/// An input the program's own checks refuse (`files.save_export`'s `file_name`).
const INPUT_INVALID: &str = "SVC_INPUT_INVALID";
/// The operating system refused to open a checked link (DSK-REC-38).
const BROWSER_FAILED: &str = "CRED_BROWSER_FAILED";
/// DSK-SIF-2.
pub(crate) const REVEAL_FAILED: &str = "FILE_REVEAL_FAILED";

/// The Service API's `ErrorSentences` over Localisation (SA-RECON-07).
pub struct DesktopErrorSentences {
    pub localisation: Arc<Localisation>,
}

impl ErrorSentences for DesktopErrorSentences {
    fn sentence(&self, code: &str) -> String {
        self.localisation.error_sentence(code, &MessageArgs::new())
    }

    /// The action of a module error is its `CodedError::repair()`.
    fn action(&self, _code: &str) -> Option<RepairAction> {
        None
    }
}

/// The modules this program's commands reach; `None` for one this build has not constructed.
/// Opens the system's file manager on an item's folder with the item selected (Finder on macOS,
/// Explorer on Windows; OrdinDesktop.md DSK-SIF-1). The error is the system's, never shown.
pub trait FolderRevealer: Send + Sync {
    fn reveal(&self, path: &std::path::Path) -> Result<(), String>;
}

#[derive(Default, Clone)]
pub struct ApiModules {
    pub backend: Option<BackendId>,
    pub journal: Option<Arc<Journal>>,
    pub approval: Option<Arc<ApprovalService>>,
    pub localisation: Option<Arc<Localisation>>,
    pub catalogue: Option<Arc<CatalogueService>>,
    pub checker: Option<Arc<Checker>>,
    pub confluence: Option<Arc<ConfluenceAdapter>>,
    pub connector: Option<Arc<ServerConnector>>,
    pub craft: Option<Arc<CraftToolkit>>,
    pub files: Option<Arc<FileService>>,
    pub home: Option<Arc<HomeSearch>>,
    /// The `JournalReader` composite of row 3.42, the source of `workspaces.tree`'s running items
    /// (OrdinDesktop.md DSK-REC-45).
    pub journal_reader: Option<Arc<dyn ordin_home_search::JournalReader>>,
    pub identity: Option<Arc<IdentityService>>,
    pub inspector: Option<Arc<PackageInspector>>,
    pub knowledge: Option<Arc<KnowledgeService>>,
    pub memory: Option<Arc<MemoryService>>,
    /// Memory's models on this computer (DSK-MD-3 to DSK-MD-12).
    pub memory_models: Option<crate::memory_models::MemoryModels>,
    pub orchestrator: Option<Arc<CrewOrchestrator>>,
    pub ordin_host: Option<Arc<OrdinHost>>,
    pub packages: Option<Arc<PackageCatalogue>>,
    pub profile: Option<Arc<OrganisationProfileService>>,
    pub projects: Option<Arc<ProjectService>>,
    pub push: Option<Arc<PushService>>,
    pub setup: Option<Arc<SetupAssistant>>,
    pub installers: Option<Arc<ordin_installers::Installers>>,
    pub resolver: Option<Arc<ordin_resolver::ResolverAndCompiler>>,
    pub sharepoint: Option<Arc<ordin_sharepoint::SharePointAdapter>>,
    pub jira: Option<Arc<ordin_jira::JiraAdapter>>,
    pub supervisor: Option<Arc<SessionSupervisor>>,
    pub usage: Option<Arc<UsagePlanner>>,
    pub workspaces: Option<Arc<WorkspaceService>>,
    pub brand: Option<Arc<Brand>>,
    /// The window shell: dialogs, quit and the appearance event. `None` without a window.
    pub shell: Option<Arc<dyn Shell>>,
    /// `<data root>/preferences.json`.
    pub preferences: Option<Arc<Preferences>>,
    /// The harness agents run with since the program started (DSK-AGM-1); `None` reads it from the
    /// preferences and the profile.
    pub harness_in_use: Option<ordin_organisation_profile::HarnessName>,
    /// `UrlOpener` over `tauri-plugin-opener` (`app.open_slack_link`).
    pub url_opener: Option<Arc<dyn UrlOpener>>,
    /// The system's file manager on an item's folder (`files.show_in_folder`, DSK-SIF-1).
    pub folder_revealer: Option<Arc<dyn FolderRevealer>>,
    /// Row 3.41a, behind `team-knowledge` (DSK-TW-3).
    #[cfg(feature = "team-knowledge")]
    pub team_knowledge: Option<Arc<ordin_team_knowledge::TeamKnowledgeService>>,
    /// Row 3.41a, behind `minutes` (DSK-MIN-1).
    #[cfg(feature = "minutes")]
    pub minutes: Option<Arc<ordin_minutes::MinutesService>>,
    /// Behind `register` (DSK-RG-1).
    #[cfg(feature = "register")]
    pub register: Option<ordin_register::RegisterService>,
    /// The MCP Front, told when a workspace's tools come or go (DSK-FN-2).
    pub tools: Option<Arc<dyn ordin_mcp_front::ToolRegistry>>,
    /// Row 3.44, behind `authoring` (plan 44 FU-007).
    #[cfg(feature = "authoring")]
    pub authoring: Option<crate::hosts_authoring::AuthoringModules>,
    /// Row 3.30b, behind `leanix` (DSK-LX-1).
    #[cfg(feature = "leanix")]
    pub leanix: Option<Arc<ordin_leanix_service::LeanixService>>,
    /// Behind `leanix` and `register` (DSK-CI-1).
    #[cfg(all(feature = "leanix", feature = "register"))]
    pub leanix_import: Option<Arc<ordin_leanix_import::LeanixImport>>,
}

pub struct DesktopServiceApi {
    modules: ApiModules,
    sentences: Arc<dyn ErrorSentences>,
    #[cfg(all(feature = "register", feature = "team-knowledge"))]
    architecture: team_architecture::TeamArchitecture,
}

impl DesktopServiceApi {
    pub fn new(modules: ApiModules, sentences: Arc<dyn ErrorSentences>) -> DesktopServiceApi {
        DesktopServiceApi {
            modules,
            sentences,
            #[cfg(all(feature = "register", feature = "team-knowledge"))]
            architecture: Default::default(),
        }
    }

    /// A `ServiceError` for `code`, with its sentence and action (ServiceApi *Error mapping*).
    fn refuse(&self, code: &str, repair: Option<RepairAction>) -> ServiceError {
        ServiceError {
            code: code.to_owned(),
            message: self.sentences.sentence(code),
            action: repair.or_else(|| self.sentences.action(code)),
            reference: None,
            held_by_run: None,
            can_start: None,
            oldest: None,
            moved_to: None,
            sha256: None,
            conflicts: None,
            items: None,
        }
    }

    /// A module error `e` → `ServiceError { code: e.code(), message, action: e.repair() or … }`.
    // spec: ordin-desktop/cross-cutting/ErrorHandling#EH-HOLD-1
    fn module_error<E: CodedError>(&self, error: E) -> ServiceError {
        ServiceError {
            held_by_run: error.held_by_run().map(Box::new),
            ..self.refuse(error.code(), error.repair())
        }
    }

    fn not_answered(&self) -> ServiceError {
        self.refuse(NOT_IN_THIS_VERSION, None)
    }

    fn handle<T: Clone>(&self, slot: &Option<T>) -> Result<T, ServiceError> {
        slot.clone().ok_or_else(|| self.not_answered())
    }

    /// One value in the serde form of another (a module type and its restated twin).
    fn restate<A: Serialize, B: DeserializeOwned>(&self, value: A) -> Result<B, ServiceError> {
        serde_json::to_value(value)
            .and_then(serde_json::from_value)
            .map_err(|_| self.refuse(INTERNAL, None))
    }

    /// `desktop-backend-name` in the active locale; the en-GB text without Localisation.
    fn backend_name(&self) -> String {
        match &self.modules.localisation {
            Some(localisation) => localisation.message(
                ordin_localisation::id::DESKTOP_BACKEND_NAME,
                &MessageArgs::new(),
            ),
            None => "This computer".to_owned(),
        }
    }

    /// A *place* input: exactly one of `workspace_id` and `scope_id` (MemoryService.md, *Service API
    /// commands*; the input check has already refused any other combination).
    fn memory_place(
        &self,
        workspace_id: Option<WorkspaceId>,
        scope_id: Option<ScopeId>,
    ) -> Result<MemoryPlace, ServiceError> {
        match (workspace_id, scope_id) {
            (Some(workspace_id), None) => Ok(MemoryPlace::Workspace(workspace_id)),
            (None, Some(scope_id)) => Ok(MemoryPlace::Scope(scope_id)),
            _ => Err(self.refuse(INTERNAL, None)),
        }
    }

    /// The wire's `ForgetTarget` as the Memory Service's (SVC-FE-1).
    fn forget_target(
        &self,
        of: ordin_service_api::commands::memory::ForgetTarget,
    ) -> ordin_memory_service::ForgetTarget {
        use ordin_service_api::commands::memory::ForgetTarget as Wire;
        match of {
            Wire::Workspace(w) => ordin_memory_service::ForgetTarget::Workspace(w),
            Wire::EveryWorkspace => ordin_memory_service::ForgetTarget::EveryWorkspace,
        }
    }

    // spec: ordin-desktop/components/ServiceApi#SVC-FE-1
    /// For each workspace forgotten: its knowledge pages are indexed again (KS-FE-1) and its team's
    /// facts are taken again (TK-FE-1), in the background, so the reply is not held by either.
    fn after_forgetting(&self, workspaces: &[WorkspaceId]) {
        let knowledge = self.modules.knowledge.clone();
        #[cfg(feature = "team-knowledge")]
        let team = self.modules.team_knowledge.clone();
        let workspaces = workspaces.to_vec();
        tokio::spawn(async move {
            for w in workspaces {
                if let Some(knowledge) = &knowledge {
                    if let Err(e) = knowledge.index_again(w).await {
                        tracing::warn!(
                            component = "service_api",
                            code = ordin_types::CodedError::code(&e),
                            "memory.forget_everything.index_again_failed"
                        );
                    }
                }
                #[cfg(feature = "team-knowledge")]
                if let Some(team) = &team {
                    if let Err(e) = team.take_again(w).await {
                        tracing::warn!(
                            component = "service_api",
                            code = ordin_types::CodedError::code(&e),
                            "memory.forget_everything.take_again_failed"
                        );
                    }
                }
            }
        });
    }

    /// One value in its serde form, for a result the owner returns unwrapped.
    fn value<A: Serialize>(&self, value: A) -> Result<serde_json::Value, ServiceError> {
        serde_json::to_value(value).map_err(|_| self.refuse(INTERNAL, None))
    }

    /// A refusal of this program's own code, with `try_again` when the Error Table marks it
    /// retryable.
    fn own_refusal(&self, code: &str, retryable: bool) -> ServiceError {
        self.refuse(code, retryable.then_some(RepairAction::TryAgain))
    }

    /// `app.quit`: the orderly shutdown of step 10, started without asking; the reply carries the
    /// number of local sessions it stops.
    fn app_quit(&self) -> Result<ordin_service_api::commands::AppQuitResult, ServiceError> {
        let shell = self.handle(&self.modules.shell)?;
        let stopping_sessions = self
            .modules
            .supervisor
            .as_ref()
            .map_or(0, |s| s.running_local_sessions());
        shell.quit(QuitTrigger::AppQuit);
        Ok(ordin_service_api::commands::AppQuitResult { stopping_sessions })
    }

    /// `app.pick_folder`: cancelled → `folder` absent; a picker failure → `DSK_PICKER_UNAVAILABLE`.
    async fn app_pick_folder(
        &self,
    ) -> Result<ordin_service_api::commands::AppPickFolderResult, ServiceError> {
        let shell = self.handle(&self.modules.shell)?;
        let folder = shell
            .pick_folder()
            .await
            .map_err(|_| self.own_refusal(PICKER_UNAVAILABLE, true))?;
        Ok(ordin_service_api::commands::AppPickFolderResult {
            folder: folder.map(|f| f.to_string_lossy().into_owned()),
        })
    }

    /// `app.pick_files` (DSK-FO-1): several files, no folders; cancelled → `files: []`; at most
    /// `PICK_FILES_MAX` paths, the rest dropped and the count logged; a picker failure →
    /// `DSK_PICKER_UNAVAILABLE`.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-FO-1
    async fn app_pick_files(
        &self,
    ) -> Result<ordin_service_api::commands::AppPickFilesResult, ServiceError> {
        let shell = self.handle(&self.modules.shell)?;
        let mut chosen = shell
            .pick_files()
            .await
            .map_err(|_| self.own_refusal(PICKER_UNAVAILABLE, true))?;
        if chosen.len() > crate::shell::PICK_FILES_MAX {
            tracing::info!(
                component = "desktop",
                chosen = chosen.len(),
                "pick_files_capped"
            );
            chosen.truncate(crate::shell::PICK_FILES_MAX);
        }
        Ok(ordin_service_api::commands::AppPickFilesResult {
            files: chosen
                .into_iter()
                .map(|f| f.to_string_lossy().into_owned())
                .collect(),
        })
    }

    /// `settings.get`: `notifications`, `display`, `what_ordin_remembers` (DSK-MEM-1) and `about`; no settings for any other section
    /// (DSK-REC-37).
    fn settings_get(
        &self,
        input: ordin_service_api::commands::SettingsSectionRef,
    ) -> Result<ordin_service_api::commands::SettingsView, ServiceError> {
        let preferences = self.handle(&self.modules.preferences)?;
        preferences
            .section(input.section)
            .ok_or_else(|| self.not_answered())
    }

    /// `settings.change` of a `notifications.*` key or `display.appearance`; a changed appearance
    /// is sent to the window as `ordin://appearance`.
    async fn settings_change(
        &self,
        input: ordin_service_api::commands::ChangeSetting,
    ) -> Result<ordin_service_api::commands::SettingView, ServiceError> {
        let preferences = self.handle(&self.modules.preferences)?;
        // spec: ordin-desktop/components/OrdinDesktop#DSK-REC-37
        if !Preferences::owns(&input.key) {
            return Err(self.refuse(INPUT_INVALID, None));
        }
        let changed = preferences.change(&input.key, &input.value).map_err(|e| {
            self.own_refusal(e.code(), e == crate::prefs::PreferenceError::WriteFailed)
        })?;
        if let (Some(appearance), Some(shell)) = (changed.appearance, &self.modules.shell) {
            shell.appearance_changed(appearance);
        }
        // DSK-MEM-1: the Memory Service enforces Settings › Memory from the next write and recall.
        // The value was checked against the same bounds, so a refusal here is not expected; it is
        // logged and the saved value is given again at the next start.
        // spec: ordin-desktop/components/OrdinDesktop#DSK-MEM-1
        // DSK-AU-2: Ordin Host follows the app's switch from the next member question.
        // spec: ordin-desktop/components/OrdinDesktop#DSK-AU-2
        if let (Some(on), Some(host)) = (changed.autonomy, &self.modules.ordin_host) {
            host.set_autonomy_enabled(on);
        }
        if let (Some(m), Some(memory)) = (changed.memory, &self.modules.memory) {
            if let Err(e) = memory.set_settings(m.settings()) {
                tracing::warn!(
                    component = "desktop",
                    code = e.code(),
                    "memory_settings_not_applied"
                );
            }
        }
        Ok(changed.view)
    }

    fn functions(&self) -> Result<crate::functions::Functions, ServiceError> {
        Ok(crate::functions::Functions {
            workspaces: self.handle(&self.modules.workspaces)?,
            tools: self.modules.tools.clone(),
            #[cfg(feature = "register")]
            register: self.modules.register.clone(),
            #[cfg(feature = "minutes")]
            minutes: self.modules.minutes.clone(),
            #[cfg(feature = "minutes")]
            journal: self.modules.journal.clone(),
        })
    }

    /// `workspaces.functions`: one for each function this build answers. A mailbox or a chat linked while
    /// its function was hidden is shown: what is in use is never out of sight.
    // spec: ordin-desktop/components/ServiceApi#SVC-FN-1
    async fn workspace_functions(
        &self,
        workspace_id: ordin_types::WorkspaceId,
    ) -> Result<Vec<ordin_service_api::commands::workspaces::FunctionView>, ServiceError> {
        let functions = self.functions()?;
        let shown = functions.workspaces.functions(workspace_id).await;
        let shown = shown.map_err(|e| self.module_error(e))?;
        let mut views = Vec::new();
        for function in crate::functions::answered() {
            let in_use = functions.in_use(workspace_id, function).await;
            let in_use = in_use.map_err(|code| self.refuse(code, None))?;
            views.push(ordin_service_api::commands::workspaces::FunctionView {
                function: self.restate(function)?,
                shown: in_use || shown.contains(&function),
                in_use,
            });
        }
        Ok(views)
    }

    /// `workspaces.set_function`.
    // spec: ordin-desktop/components/ServiceApi#SVC-FN-2
    // spec: ordin-desktop/components/OrdinDesktop#DSK-FN-2
    async fn set_workspace_function(
        &self,
        input: ordin_service_api::commands::workspaces::WorkspacesSetFunctionInput,
    ) -> Result<ordin_service_api::commands::workspaces::FunctionView, ServiceError> {
        let functions = self.functions()?;
        let (workspace, on) = (input.workspace_id, input.on);
        let function: ordin_workspaces::WorkspaceFunction = self.restate(input.function)?;
        if !crate::functions::answered().any(|f| f == function) {
            return Err(self.refuse(INPUT_INVALID, None));
        }
        let in_use = functions.in_use(workspace, function).await;
        let in_use = in_use.map_err(|code| self.refuse(code, None))?;
        if in_use && !on {
            return Err(self.module_error(ordin_workspaces::WorkspaceError::FunctionInUse));
        }
        functions
            .workspaces
            .set_function(workspace, function, on)
            .await
            .map_err(|e| self.module_error(e))?;
        functions.follow(workspace, function, on).await;
        // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-18
        #[cfg(all(feature = "register", feature = "team-knowledge"))]
        self.architecture.look_again();
        Ok(ordin_service_api::commands::workspaces::FunctionView {
            function: input.function,
            shown: on,
            in_use,
        })
    }

    /// `app.agent_settings` (DSK-AGM-1): the person's own choices, each level's default and whether
    /// each harness is set up on this computer.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-AGM-1
    async fn app_agent_settings(
        &self,
    ) -> Result<ordin_service_api::commands::AgentSettingsView, ServiceError> {
        let preferences = self.handle(&self.modules.preferences)?;
        let snapshot = self.handle(&self.modules.profile)?.current();
        let agents = preferences.read().agents;
        // An unreadable list of harnesses shows each one as not found; it never blocks the section.
        let attachments = match &self.modules.setup {
            Some(setup) => setup.harness_attachments().await.unwrap_or_default(),
            None => Vec::new(),
        };
        let in_use = self
            .modules
            .harness_in_use
            .unwrap_or_else(|| crate::agent_settings::harness_to_use(&agents, &snapshot));
        Ok(crate::agent_settings::view(
            &agents,
            &snapshot,
            in_use,
            &attachments,
        ))
    }

    /// `app.change_agent_setting` (DSK-AGM-1): the change stored, then the models and efforts given
    /// to the Usage Planner, which uses them from the next step. A harness change takes effect when
    /// the program next starts.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-AGM-1
    async fn app_change_agent_setting(
        &self,
        input: ordin_service_api::commands::ChangeAgentSetting,
    ) -> Result<ordin_service_api::commands::AgentSettingsView, ServiceError> {
        let preferences = self.handle(&self.modules.preferences)?;
        let stored = preferences.change_agents(&input).map_err(|e| {
            self.own_refusal(e.code(), e == crate::prefs::PreferenceError::WriteFailed)
        })?;
        if let Some(usage) = &self.modules.usage {
            usage.set_personal_choices(stored.choices());
        }
        self.app_agent_settings().await
    }

    /// `setup.choose_harness` (DSK-CHO-2, DSK-CHO-4): the answer kept through the Setup Assistant,
    /// then the harness to use worked out again from the stored preferences. The same harness as
    /// the one wired at row 3.19 → `{ restarting: false }`, and the guided run goes on. Another →
    /// `{ restarting: true }`, and the shutdown with `HarnessChosen` starts on its own task, so this
    /// answer is not held back by it.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-CHO-2
    // spec: ordin-desktop/components/OrdinDesktop#DSK-CHO-4
    async fn setup_choose_harness(
        &self,
        input: ordin_service_api::commands::setup::ChooseHarness,
    ) -> Result<ordin_service_api::commands::setup::ChooseHarnessResult, ServiceError> {
        let setup = self.handle(&self.modules.setup)?;
        setup
            .choose_harness(input.harness)
            .await
            .map_err(|e| self.module_error(e))?;
        let preferences = self.handle(&self.modules.preferences)?;
        let snapshot = self.handle(&self.modules.profile)?.current();
        let to_use = crate::agent_settings::harness_to_use(&preferences.read().agents, &snapshot);
        let in_use = self.modules.harness_in_use.unwrap_or(to_use);
        let restarting = to_use != in_use;
        if restarting {
            tracing::info!(
                component = "desktop",
                harness = format!("{to_use:?}").as_str(),
                "harness_chosen_restart"
            );
            if let Some(shell) = &self.modules.shell {
                shell.quit(QuitTrigger::HarnessChosen);
            }
        }
        Ok(ordin_service_api::commands::setup::ChooseHarnessResult { restarting })
    }

    /// `files.save_export`: the name checked, the save dialog, then an atomic UTF-8 write. The text
    /// is never logged.
    async fn files_save_export(
        &self,
        input: ordin_service_api::commands::FilesSaveExportInput,
    ) -> Result<ordin_service_api::commands::SavedCopy, ServiceError> {
        if !crate::shell::export_name_valid(&input.file_name) {
            return Err(self.refuse(INPUT_INVALID, None));
        }
        let shell = self.handle(&self.modules.shell)?;
        let path = shell
            .save_path(&input.file_name)
            .await
            .ok_or_else(|| self.own_refusal(DIALOG_CANCELLED, false))?;
        crate::shell::write_atomically(&path, input.text.as_bytes())
            .map_err(|_| self.own_refusal(SAVE_COPY_FAILED, true))?;
        Ok(ordin_service_api::commands::SavedCopy {
            saved_path: path.to_string_lossy().into_owned(),
        })
    }

    /// `files.save_picture`: the name and the PNG checked, the save dialog, then an atomic write. The
    /// name, the path and the picture are never logged.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-RG-12
    async fn files_save_picture(
        &self,
        input: ordin_service_api::commands::FilesSavePictureInput,
    ) -> Result<ordin_service_api::commands::SavedCopy, ServiceError> {
        use base64::Engine as _;
        let png = base64::engine::general_purpose::STANDARD
            .decode(&input.png_b64)
            .ok()
            .filter(|bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
            .filter(|_| crate::shell::export_name_valid(&input.file_name))
            .ok_or_else(|| self.refuse(INPUT_INVALID, None))?;
        let shell = self.handle(&self.modules.shell)?;
        let path = shell
            .save_path(&input.file_name)
            .await
            .ok_or_else(|| self.own_refusal(DIALOG_CANCELLED, false))?;
        crate::shell::write_atomically(&path, &png)
            .map_err(|_| self.own_refusal(SAVE_COPY_FAILED, true))?;
        Ok(ordin_service_api::commands::SavedCopy {
            saved_path: path.to_string_lossy().into_owned(),
        })
    }

    /// `files.save_exports` (DSK-EXA-1): every name checked, one folder picker, then an atomic UTF-8
    /// write of each file; a name already in the folder gains " (2)", " (3)" and so on, so nothing is
    /// overwritten. The texts are never logged.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-EXA-1
    async fn files_save_exports(
        &self,
        input: ordin_service_api::commands::FilesSaveExportsInput,
    ) -> Result<ordin_service_api::commands::SavedExports, ServiceError> {
        if input
            .files
            .iter()
            .any(|f| !crate::shell::export_name_valid(&f.file_name))
        {
            return Err(self.refuse(INPUT_INVALID, None));
        }
        let shell = self.handle(&self.modules.shell)?;
        let folder = shell
            .pick_folder()
            .await
            .map_err(|_| self.own_refusal(PICKER_UNAVAILABLE, true))?
            .ok_or_else(|| self.own_refusal(DIALOG_CANCELLED, false))?;
        let mut saved = 0u32;
        for f in &input.files {
            let path = crate::shell::free_path(&folder, &f.file_name);
            crate::shell::write_atomically(&path, f.text.as_bytes())
                .map_err(|_| self.own_refusal(SAVE_COPY_FAILED, true))?;
            saved += 1;
        }
        Ok(ordin_service_api::commands::SavedExports {
            folder: folder.to_string_lossy().into_owned(),
            saved,
        })
    }

    /// `app.open_slack_link`: a Slack permalink opened in the person's browser; anything else →
    /// `DSK_LINK_REFUSED`, nothing opened.
    fn app_open_slack_link(
        &self,
        input: ordin_service_api::commands::AppOpenSlackLinkInput,
    ) -> Result<ordin_service_api::Done, ServiceError> {
        if !crate::shell::is_slack_permalink(&input.url) {
            tracing::warn!(component = "desktop", code = LINK_REFUSED, "link_refused");
            return Err(self.own_refusal(LINK_REFUSED, false));
        }
        let opener = self.handle(&self.modules.url_opener)?;
        // spec: ordin-desktop/components/OrdinDesktop#DSK-REC-38
        opener.open(&input.url).map_err(|_| {
            tracing::warn!(
                component = "desktop",
                command = "app.open_slack_link",
                "link_open_failed"
            );
            self.own_refusal(BROWSER_FAILED, true)
        })?;
        Ok(ordin_service_api::Done {})
    }

    /// `app.open_web_page` (DSK-WEB-1): a page ordin names, opened at its fixed address in the
    /// person's browser; the address is logged nowhere.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-WEB-1
    pub(crate) fn app_open_web_page(
        &self,
        input: ordin_service_api::commands::OpenWebPage,
    ) -> Result<ordin_service_api::Done, ServiceError> {
        let opener = self.handle(&self.modules.url_opener)?;
        opener
            .open(crate::shell::web_page_address(input.page))
            .map_err(|_| {
                tracing::warn!(
                    component = "desktop",
                    command = "app.open_web_page",
                    page = ordin_types::log::wire_word(&input.page).as_str(),
                    "link_open_failed"
                );
                self.own_refusal(BROWSER_FAILED, true)
            })?;
        Ok(ordin_service_api::Done {})
    }

    /// `app.open_link` (DSK-OL-1, DSK-OL-2): a web address the person followed in Markdown text,
    /// opened in the default browser. Anything but an `http`/`https` address is refused and nothing
    /// is opened. The log line carries the host, never the address.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-OL-1
    pub(crate) fn app_open_link(
        &self,
        input: ordin_service_api::commands::AppOpenLinkInput,
    ) -> Result<ordin_service_api::Done, ServiceError> {
        if !ordin_service_api::commands::is_web_link(&input.url) {
            tracing::warn!(
                component = "desktop",
                command = "app.open_link",
                code = LINK_REFUSED,
                "link_refused"
            );
            return Err(self.own_refusal(LINK_REFUSED, false));
        }
        let opener = self.handle(&self.modules.url_opener)?;
        // spec: ordin-desktop/components/OrdinDesktop#DSK-OL-2
        opener.open(&input.url).map_err(|_| {
            let host = ordin_service_api::commands::web_link_host(&input.url).unwrap_or_default();
            tracing::warn!(
                component = "desktop",
                command = "app.open_link",
                host = host.as_str(),
                "link_open_failed"
            );
            self.own_refusal(BROWSER_FAILED, true)
        })?;
        Ok(ordin_service_api::Done {})
    }

    /// `files.show_in_folder` (DSK-SIF-1, DSK-SIF-2): the item, confined to its place, shown selected
    /// in the system's file manager. The log line carries the place, never the path.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-SIF-1
    pub(crate) async fn files_show_in_folder(
        &self,
        input: ordin_service_api::commands::files::FilesShowInFolderInput,
    ) -> Result<ordin_service_api::Done, ServiceError> {
        let revealer = self.handle(&self.modules.folder_revealer)?;
        let files = self.handle(&self.modules.files)?;
        let target = files
            .item_path(input.place_id, &input.path)
            .await
            .map_err(|e| self.module_error(e))?;
        // spec: ordin-desktop/components/OrdinDesktop#DSK-SIF-2
        revealer.reveal(&target).map_err(|error| {
            // The system's error may quote the path: it is masked before the line is written.
            let error = error.replace(target.to_string_lossy().as_ref(), "<item>");
            tracing::warn!(
                component = "desktop",
                place_id = input.place_id.to_string().as_str(),
                error = error.as_str(),
                "folder_reveal_failed"
            );
            self.own_refusal(REVEAL_FAILED, true)
        })?;
        Ok(ordin_service_api::Done {})
    }

    /// `files.move` (FileService.md *Service API command (added)*): a workspace in the Bin refuses
    /// the move; both places must be the workspace's.
    // spec: ordin-desktop/components/FileService#FS-MV-1
    pub(crate) async fn files_move(
        &self,
        input: ordin_service_api::commands::files::FilesMoveInput,
    ) -> Result<ordin_service_api::commands::files::Moved, ServiceError> {
        let files = self.handle(&self.modules.files)?;
        let workspaces = self.handle(&self.modules.workspaces)?;
        let workspace = workspaces
            .get(input.workspace_id)
            .await
            .map_err(|e| self.module_error(e))?;
        if workspace.moved_to_bin_at.is_some() {
            return Err(self.module_error(ordin_files::FileError::MovePlaceRefused));
        }
        let places = workspaces
            .places(input.workspace_id)
            .await
            .map_err(|e| self.module_error(e))?;
        for wanted in [input.from_place, input.to_place] {
            if !places.iter().any(|place| place.id == wanted) {
                return Err(self.module_error(ordin_files::FileError::PlaceNotFound));
            }
        }
        // spec: ordin-desktop/components/ServiceApi#SVC-GR-6
        if workspace.own_folder_place_id == input.to_place {
            self.ensure_group_folder(input.workspace_id, &input.to_folder)
                .await?;
        }
        let on_clash = match input.on_clash {
            ordin_service_api::commands::files::OnClash::Ask => ordin_files::OnClash::Ask,
            ordin_service_api::commands::files::OnClash::KeepBoth => ordin_files::OnClash::KeepBoth,
        };
        let moved = files
            .move_entry(ordin_files::MoveEntry {
                from_place: input.from_place,
                from: input.from,
                to_place: input.to_place,
                to_folder: input.to_folder,
                on_clash,
            })
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(moved)
    }

    /// SVC-GR-6: before an own file is put in a group, the group's folder (and the folders of the
    /// groups above it) are made on disk. `folder` is a place folder ("" or ending with `/`); the
    /// top needs nothing. `WS_GROUP_NOT_FOUND` is answered as is and nothing is moved or imported.
    // spec: ordin-desktop/components/ServiceApi#SVC-GR-6
    async fn ensure_group_folder(
        &self,
        workspace_id: ordin_types::WorkspaceId,
        folder: &str,
    ) -> Result<(), ServiceError> {
        let path = folder.trim_end_matches('/');
        // SVC-GR-6 (amended 2026-12-08): the knowledge folder holds no groups (WS-GR filing never
        // reaches it), so a move or import into it is not a group's and is not checked here.
        if path.is_empty() || path.split('/').next() == Some(KNOWLEDGE_FOLDER) {
            return Ok(());
        }
        let workspaces = self.handle(&self.modules.workspaces)?;
        workspaces
            .ensure_group_folder(workspace_id, path)
            .await
            .map_err(|e| self.module_error(e))
    }

    /// `files.import` (SVC-GR-6): into a workspace's own folder, the group's folder is made first;
    /// the workspace is the one whose own folder the place is.
    // spec: ordin-desktop/components/ServiceApi#SVC-GR-6
    pub(crate) async fn files_import(
        &self,
        input: ordin_service_api::commands::files::FilesImportInput,
    ) -> Result<Vec<ordin_service_api::commands::files::FileEntry>, ServiceError> {
        let files = self.handle(&self.modules.files)?;
        let workspaces = self.handle(&self.modules.workspaces)?;
        if !input.folder.is_empty() {
            let mut own = None;
            for filter in [
                ordin_workspaces::WorkspaceListFilter::NotInBin,
                ordin_workspaces::WorkspaceListFilter::InBin,
            ] {
                let listed = workspaces
                    .list(filter)
                    .await
                    .map_err(|e| self.module_error(e))?;
                own = listed
                    .into_iter()
                    .find(|w| w.own_folder_place_id == input.place_id);
                if own.is_some() {
                    break;
                }
            }
            if let Some(workspace) = own {
                self.ensure_group_folder(workspace.id, &input.folder)
                    .await?;
            }
        }
        let place_id = self.restate(input.place_id)?;
        let sources = self.restate(input.sources)?;
        let out = files
            .import_files(place_id, &input.folder, sources)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(out)
    }

    /// SVC-FO-4: the workspace of a folder command is present and not in ordin's Bin, and the place
    /// is one of its places.
    // spec: ordin-desktop/components/ServiceApi#SVC-FO-4
    async fn folder_place_check(
        &self,
        workspace_id: ordin_types::WorkspaceId,
        place_id: ordin_types::PlaceId,
    ) -> Result<(), ServiceError> {
        let workspaces = self.handle(&self.modules.workspaces)?;
        let workspace = match workspaces.get(workspace_id).await {
            Ok(w) => w,
            Err(_) => return Err(self.module_error(ordin_files::FileError::FolderPlaceRefused)),
        };
        if workspace.moved_to_bin_at.is_some() {
            return Err(self.module_error(ordin_files::FileError::FolderPlaceRefused));
        }
        let places = workspaces
            .places(workspace_id)
            .await
            .map_err(|e| self.module_error(e))?;
        if !places.iter().any(|place| place.id == place_id) {
            return Err(self.module_error(ordin_files::FileError::PlaceNotFound));
        }
        Ok(())
    }

    /// `files.create_folder` (SVC-FO-1).
    // spec: ordin-desktop/components/ServiceApi#SVC-FO-1
    pub(crate) async fn files_create_folder(
        &self,
        input: ordin_service_api::commands::files::FilesCreateFolderInput,
    ) -> Result<ordin_service_api::commands::files::FileEntry, ServiceError> {
        self.folder_place_check(input.workspace_id, input.place_id)
            .await?;
        let files = self.handle(&self.modules.files)?;
        let entry = files
            .create_folder(input.place_id, &input.parent, &input.name)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(entry)
    }

    /// `files.create_document` (SVC-ND-1): in a workspace's own folder a group gets its folder first.
    // spec: ordin-desktop/components/ServiceApi#SVC-ND-1
    pub(crate) async fn files_create_document(
        &self,
        input: ordin_service_api::commands::files::FilesCreateDocumentInput,
    ) -> Result<ordin_service_api::commands::files::FileEntry, ServiceError> {
        self.folder_place_check(input.workspace_id, input.place_id)
            .await?;
        let own = self
            .handle(&self.modules.workspaces)?
            .get(input.workspace_id)
            .await
            .map_err(|e| self.module_error(e))?
            .own_folder_place_id;
        if own == input.place_id {
            self.ensure_group_folder(input.workspace_id, &input.folder)
                .await?;
        }
        let files = self.handle(&self.modules.files)?;
        let entry = files
            .create_document(input.place_id, &input.folder, &input.name)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(entry)
    }

    /// `files.rename` (SVC-FO-2).
    // spec: ordin-desktop/components/ServiceApi#SVC-FO-2
    pub(crate) async fn files_rename(
        &self,
        input: ordin_service_api::commands::files::FilesRenameInput,
    ) -> Result<ordin_service_api::commands::files::Moved, ServiceError> {
        self.folder_place_check(input.workspace_id, input.place_id)
            .await?;
        let files = self.handle(&self.modules.files)?;
        let moved = files
            .rename_entry(input.place_id, &input.path, &input.new_name)
            .await
            .map_err(|e| self.module_error(e))?;
        self.restate(moved)
    }

    /// `files.move_folder_to_bin` (SVC-FO-3).
    // spec: ordin-desktop/components/ServiceApi#SVC-FO-3
    pub(crate) async fn files_move_folder_to_bin(
        &self,
        input: ordin_service_api::commands::files::FilesMoveFolderToBinInput,
    ) -> Result<ordin_service_api::commands::files::FolderBinTicket, ServiceError> {
        self.folder_place_check(input.workspace_id, input.place_id)
            .await?;
        let files = self.handle(&self.modules.files)?;
        let ticket = files
            .move_folder_to_bin(input.place_id, &input.path)
            .await
            .map_err(|e| self.module_error(e))?;
        self.refile_links(input.workspace_id, input.place_id, &ticket.path, true)
            .await;
        self.restate(ticket)
    }

    /// SVC-LF-5 and SVC-LF-6: after a folder of the workspace's own folder is binned or restored,
    /// the links filed in it move with it. A failure is logged and the folder command still answers.
    // spec: ordin-desktop/components/ServiceApi#SVC-LF-5
    // spec: ordin-desktop/components/ServiceApi#SVC-LF-6
    async fn refile_links(
        &self,
        workspace_id: ordin_types::WorkspaceId,
        place_id: ordin_types::PlaceId,
        path: &str,
        binned: bool,
    ) {
        let Ok(workspaces) = self.handle(&self.modules.workspaces) else {
            return;
        };
        let Ok(workspace) = workspaces.get(workspace_id).await else {
            return;
        };
        if workspace.own_folder_place_id != place_id {
            return;
        }
        let folder = path.trim_end_matches('/');
        let refiled = if binned {
            workspaces.refile_for_bin(workspace_id, folder).await
        } else {
            workspaces.refile_after_restore(workspace_id, folder).await
        };
        if refiled.is_err() {
            tracing::warn!(
                component = "service_api",
                workspace_id = workspace_id.to_string().as_str(),
                "links_refile_failed"
            );
        }
    }

    /// `workspaces.add_link` (SVC-LF-4): with a folder, the folder is checked first, and the new
    /// link is filed there; a filing that fails after the add leaves the link at the top.
    // spec: ordin-desktop/components/ServiceApi#SVC-LF-4
    pub(crate) async fn workspaces_add_link(
        &self,
        input: ordin_service_api::commands::workspaces::WorkspacesAddLinkInput,
    ) -> Result<ordin_service_api::commands::workspaces::SourceLink, ServiceError> {
        let workspaces = self.handle(&self.modules.workspaces)?;
        let workspace_id = input.workspace_id;
        let folder = input.folder.filter(|f| !f.is_empty());
        if let Some(folder) = &folder {
            workspaces
                .check_link_folder(workspace_id, folder)
                .await
                .map_err(|e| self.module_error(e))?;
        }
        let location = self.restate(input.location)?;
        let link = workspaces
            .add_link(workspace_id, location, input.display_name)
            .await
            .map_err(|e| self.module_error(e))?;
        self.open_repository_project(&link).await;
        let Some(folder) = folder else {
            return self.restate(link);
        };
        match workspaces.file_link(link.id, &folder).await {
            Ok(filed) => self.restate(filed),
            Err(_) => {
                tracing::warn!(
                    component = "service_api",
                    source_link_id = link.id.to_string().as_str(),
                    "link_file_after_add_failed"
                );
                self.restate(link)
            }
        }
    }

    /// PRJ-CG-10: at start, each active `git_repository_folder` link of every workspace not in the bin
    /// is opened as a project; one already open is left alone and a refusal is logged, never undoing
    /// the link.
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-10
    pub(crate) async fn open_linked_repositories(&self) {
        let Some(workspaces) = self.modules.workspaces.as_ref() else {
            return;
        };
        let Ok(all) = workspaces
            .list(ordin_workspaces::WorkspaceListFilter::NotInBin)
            .await
        else {
            tracing::warn!(component = "service_api", "linked_repositories_unread");
            return;
        };
        for workspace in all {
            match workspaces.source_links(workspace.id).await {
                Ok(links) => {
                    for link in &links {
                        self.open_repository_project(link).await;
                    }
                }
                Err(error) => tracing::warn!(
                    component = "service_api",
                    workspace_id = workspace.id.to_string().as_str(),
                    code = error.code(),
                    "linked_repositories_unread"
                ),
            }
        }
    }

    /// PRJ-CG-11: after a `git_repository_folder` link is removed, its project is closed unless another
    /// active link of any workspace still holds the same place. A failure is logged; the removal stands.
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-11
    pub(crate) async fn close_unlinked_repository(
        &self,
        link: &ordin_types::domain::places::SourceLink,
    ) {
        if link.kind != ordin_types::domain::places::SourceLinkKind::GitRepositoryFolder {
            return;
        }
        let (Some(place), Some(projects), Some(workspaces)) = (
            link.place_id,
            self.modules.projects.as_ref(),
            self.modules.workspaces.as_ref(),
        ) else {
            return;
        };
        if let Ok(all) = workspaces
            .list(ordin_workspaces::WorkspaceListFilter::NotInBin)
            .await
        {
            for workspace in all {
                let Ok(links) = workspaces.source_links(workspace.id).await else {
                    continue;
                };
                if links.iter().any(|l| {
                    l.id != link.id
                        && l.place_id == Some(place)
                        && l.state == ordin_types::domain::places::SourceLinkState::Active
                }) {
                    return;
                }
            }
        }
        match projects.project_for_place(place).await {
            Ok(Some(project)) => {
                if let Err(error) = projects.close_project(project.id).await {
                    tracing::warn!(
                        component = "service_api",
                        source_link_id = link.id.to_string().as_str(),
                        code = error.code(),
                        "repository_project_close_failed"
                    );
                }
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(
                component = "service_api",
                source_link_id = link.id.to_string().as_str(),
                code = error.code(),
                "repository_project_close_failed"
            ),
        }
    }

    /// A repository folder that became an active link of a workspace is opened as a project by the
    /// program (ProjectService.md *Who calls what*: `open_project` on `source_link_added` of kind
    /// `git_repository_folder`), so the Code group finds it with `projects.for_place` (PRJ-CG-1) and
    /// its files can be edited. One already open is left as it is. A refusal never undoes the link:
    /// it is logged, and the Code row then shows `PROJ_NOT_FOUND` as SM-CG-2 states.
    // spec: ordin-desktop/components/ProjectService#PRJ-CG-1
    pub(crate) async fn open_repository_project(
        &self,
        link: &ordin_types::domain::places::SourceLink,
    ) {
        if link.kind != ordin_types::domain::places::SourceLinkKind::GitRepositoryFolder
            || link.state != ordin_types::domain::places::SourceLinkState::Active
        {
            return;
        }
        let (Some(place), Some(projects)) = (link.place_id, self.modules.projects.as_ref()) else {
            return;
        };
        match projects.open_project(place, link.workspace_id).await {
            Ok(_) | Err(ordin_projects::ProjectError::PlaceAlreadyOpen) => {}
            Err(error) => tracing::warn!(
                component = "service_api",
                source_link_id = link.id.to_string().as_str(),
                code = error.code(),
                "repository_project_open_failed"
            ),
        }
    }

    /// `files.restore_folder_from_bin` (SVC-FO-3): the ticket names its own place.
    pub(crate) async fn files_restore_folder_from_bin(
        &self,
        input: ordin_service_api::commands::files::FilesRestoreFolderFromBinInput,
    ) -> Result<ordin_service_api::commands::files::FileEntry, ServiceError> {
        let files = self.handle(&self.modules.files)?;
        let ticket: ordin_files::FolderBinTicket = self.restate(input.ticket)?;
        let entry = files
            .restore_folder_from_bin(&ticket)
            .await
            .map_err(|e| self.module_error(e))?;
        if let Some(workspace_id) = input.workspace_id {
            self.refile_links(workspace_id, ticket.place_id, &ticket.path, false)
                .await;
        }
        self.restate(entry)
    }

    /// `brand.get`: the active pack, its strings for the active locale and the newest refusal
    /// (Brand.md, *Service API commands*; the pack's fields as the owner keeps them).
    fn brand_get(
        &self,
    ) -> Result<ordin_service_api::commands::brand::BrandGetResult, ServiceError> {
        use ordin_service_api::commands::brand::{
            BrandGetResult, BrandGetResultLinks, BrandGetResultRefusal,
        };
        let brand = self.handle(&self.modules.brand)?;
        let pack = brand.active();
        let refusal = brand.last_refusal().map(|refused| BrandGetResultRefusal {
            brand_identifier: refused.brand_identifier.clone(),
            version: refused.version.clone(),
            reason: refused.refusal_reason.clone().unwrap_or_default(),
            received_at: refused.received_at,
        });
        Ok(BrandGetResult {
            brand_identifier: pack.brand_identifier.clone(),
            version: pack.version.clone(),
            source: pack.source,
            strings: brand.strings(),
            design_tokens: pack.design_tokens.clone(),
            links: BrandGetResultLinks {
                help_url: pack.help_url.clone(),
                support_url: pack.support_url.clone(),
                privacy_url: pack.privacy_url.clone(),
            },
            font_count: u8::try_from(pack.font_file_paths.len()).unwrap_or(u8::MAX),
            refusal,
        })
    }

    /// `runs.get`'s `progress`: the run's newest progress lines and its current plan (SVC-PG-1).
    /// `None`, logged, when the journal is not built or either read fails; `runs.get` still answers.
    // spec: ordin-desktop/components/ServiceApi#SVC-PG-1
    async fn run_progress_so_far(
        &self,
        run_id: ordin_types::RunId,
    ) -> Option<ordin_service_api::commands::runs::RunProgressSoFar> {
        let journal = self.modules.journal.clone()?;
        // Read first: every event at or below it is already committed, so the reply covers it.
        let last_seq = journal.last_seq();
        let read = async {
            let events = journal.progress_of(run_id, 200).await?;
            let steps = journal.current_plan(run_id).await?;
            Ok::<_, ordin_journal::JournalError>((events, steps))
        }
        .await;
        match read {
            Ok((events, steps)) => {
                let count = events
                    .last()
                    .and_then(|e| e.data.get("progress")?.get("count"))
                    .and_then(|c| serde_json::from_value(c.clone()).ok());
                let lines = events
                    .iter()
                    .filter_map(|e| e.data.get("progress")?.get("line")?.as_str())
                    .map(str::to_owned)
                    .collect();
                let last_seq = events.iter().map(|e| e.seq).fold(last_seq, u64::max);
                Some(ordin_service_api::commands::runs::RunProgressSoFar {
                    lines,
                    count,
                    plan_version: steps.first().map(|s| s.plan_version),
                    steps,
                    last_seq,
                })
            }
            Err(e) => {
                tracing::warn!(
                    component = "service_api",
                    run_id = %run_id,
                    code = ordin_types::CodedError::code(&e),
                    "svc.run_progress_not_read"
                );
                None
            }
        }
    }

    /// `service.hello` (DSK-UP-8).
    fn hello(&self) -> Result<ServiceHello, ServiceError> {
        let journal = self.handle(&self.modules.journal)?;
        Ok(ServiceHello {
            api_version: ServiceApiVersion::CURRENT,
            backend: self.handle(&self.modules.backend)?,
            // spec: ordin-desktop/components/OrdinDesktop#DSK-REC-5
            backend_name: self.backend_name(),
            profile: BackendProfile::Desktop,
            last_seq: journal.last_seq(),
            groups: self.groups().iter().map(|g| (*g).to_owned()).collect(),
        })
    }
}

/// Who pressed: the screens of this computer, or a paired desktop.
fn press_origin(ctx: &CallContext) -> PressOrigin {
    match &ctx.origin {
        CallOrigin::LocalScreens => PressOrigin::LocalScreen,
        CallOrigin::PairedDesktop { computer_name, .. } => PressOrigin::PairedDesktop {
            computer_name: computer_name.clone(),
        },
    }
}

include!("service_api_rows.rs");

#[path = "service_api_screens.rs"]
mod screens;

#[path = "service_api_owners.rs"]
pub(crate) mod owners;

#[path = "service_api/team.rs"]
mod team;
#[cfg(all(feature = "register", feature = "team-knowledge"))]
#[path = "service_api/team_architecture.rs"]
mod team_architecture;

#[path = "service_api/dashboards.rs"]
mod dashboards;

#[path = "service_api/knowledge_export.rs"]
mod knowledge_export;

#[path = "service_api/move_app.rs"]
mod move_app;
#[path = "service_api/projects_clone.rs"]
mod projects_clone;
#[path = "service_api/ssh_keys.rs"]
mod ssh_keys;

#[path = "service_api/minutes.rs"]
mod minutes;
// spec: ordin-desktop/components/ServiceApi#SVC-RG-1
#[cfg(feature = "register")]
mod register;
#[cfg(not(feature = "register"))]
impl DesktopServiceApi {
    /// A build without `register` keeps none.
    pub(in crate::service_api) async fn register_workspace_removed(
        &self,
        _id: ordin_types::WorkspaceId,
    ) {
    }
}
// spec: ordin-desktop/components/ServiceApi#SVC-TS-1
#[cfg(feature = "team-workspace")]
#[path = "service_api/team_carrier.rs"]
mod team_carrier;

#[path = "service_api/leanix.rs"]
mod leanix;

#[cfg(all(test, feature = "leanix"))]
#[path = "service_api/leanix_tests.rs"]
mod leanix_tests;

#[path = "service_api/builder.rs"]
mod builder;

#[cfg(all(test, feature = "register", feature = "minutes"))]
#[path = "service_api/functions_tests.rs"]
mod functions_tests;

#[cfg(all(test, feature = "register"))]
#[path = "service_api/register_tests.rs"]
mod register_tests;

#[cfg(all(test, feature = "register", feature = "team-knowledge"))]
#[path = "service_api/shared_register_tests.rs"]
mod shared_register_tests;

#[cfg(all(
    test,
    feature = "leanix",
    feature = "register",
    feature = "team-knowledge"
))]
#[path = "service_api/leanix_import_tests.rs"]
mod leanix_import_tests;

#[cfg(all(test, feature = "authoring"))]
#[path = "service_api/builder_tests.rs"]
mod builder_tests;

#[cfg(all(test, feature = "minutes"))]
#[path = "service_api/minutes_tests.rs"]
mod minutes_tests;

/// The body of one generated method: the rows written here, then the delegations of
/// [`delegate!`], then every other row.
macro_rules! answer {
    ($api:expr, $ctx:expr, $input:expr, service_hello) => {{
        let _ = ($ctx, $input);
        $api.hello()
    }};
    ($api:expr, $ctx:expr, $input:expr, approval_decide) => {{
        let approval = $api.handle(&$api.modules.approval)?;
        let press = $api.restate($input)?;
        let outcome = approval
            .decide(press, press_origin($ctx))
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(outcome)
    }};
    ($api:expr, $ctx:expr, $input:expr, approval_list_pending) => {{
        let _ = $ctx;
        let approval = $api.handle(&$api.modules.approval)?;
        let input = $input;
        let page = approval
            .list_pending(input.workspace_id, input.cursor)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(page)
    }};
    ($api:expr, $ctx:expr, $input:expr, approval_get) => {{
        let _ = $ctx;
        let approval = $api.handle(&$api.modules.approval)?;
        let record = approval
            .get($input.approval_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(record)
    }};
    // `home.view` is HomeAndSearch.md's `home(filter)`.
    ($api:expr, $ctx:expr, $input:expr, home_view) => {{
        let _ = $ctx;
        let home = $api.handle(&$api.modules.home)?;
        let input = $input;
        let view = home
            .home(input.workspace_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(view)
    }};
    // `search.query` is HomeAndSearch.md's `search(query, current)`.
    ($api:expr, $ctx:expr, $input:expr, search_query) => {{
        let _ = $ctx;
        let home = $api.handle(&$api.modules.home)?;
        let input = $input;
        let answer = home
            .search(&input.query, input.current_workspace_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(answer)
    }};
    // `workspaces.links` is WorkspaceService.md's `source_links(id)`.
    ($api:expr, $ctx:expr, $input:expr, workspaces_links) => {{
        let _ = $ctx;
        let workspaces = $api.handle(&$api.modules.workspaces)?;
        let links = workspaces
            .source_links($input.workspace_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(links)
    }};
    // `runs.stop` calls `cancel` (SessionSupervisor.md, *Service API commands*).
    ($api:expr, $ctx:expr, $input:expr, runs_stop) => {{
        let _ = $ctx;
        let supervisor = $api.handle(&$api.modules.supervisor)?;
        supervisor
            .cancel($input.run_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(ordin_service_api::Done {})
    }};
    // `runs.answer` calls `resume_with_decision(Answer)` (SessionSupervisor.md).
    ($api:expr, $ctx:expr, $input:expr, runs_answer) => {{
        let _ = $ctx;
        let supervisor = $api.handle(&$api.modules.supervisor)?;
        let input = $input;
        supervisor
            .resume_with_decision(
                input.run_id,
                ordin_runtime_adapter::ResumeDecision::Answer { text: input.text },
            )
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(ordin_service_api::Done {})
    }};
    // `crews.stop`: the Crew Orchestrator's `kill`.
    ($api:expr, $ctx:expr, $input:expr, crews_stop) => {{
        let _ = $ctx;
        let orchestrator = $api.handle(&$api.modules.orchestrator)?;
        orchestrator
            .kill($input.crew_run_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(ordin_service_api::Done {})
    }};
    // `crews.choose_differently`: the Crew Orchestrator's `choose_differently` (SVC-AU-2, DSK-AU-3).
    // spec: ordin-desktop/components/OrdinDesktop#DSK-AU-3
    ($api:expr, $ctx:expr, $input:expr, crews_choose_differently) => {{
        let _ = $ctx;
        let input = $input;
        let orchestrator = $api.handle(&$api.modules.orchestrator)?;
        let choice = match input.choice {
            ordin_service_api::commands::crews::ChangedChoice::Option { option } => {
                ordin_crew_orchestrator::ChangedChoice::Option { option }
            }
            ordin_service_api::commands::crews::ChangedChoice::Other { text } => {
                ordin_crew_orchestrator::ChangedChoice::Other { text }
            }
        };
        let delivered = orchestrator
            .choose_differently(input.crew_run_id, input.decision_id, choice)
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(
            ordin_service_api::commands::crews::CrewsChooseDifferentlyResult {
                delivered: match delivered {
                    ordin_crew_orchestrator::ChangeDelivery::Told => {
                        ordin_service_api::commands::crews::ChangeDelivery::Told
                    }
                    ordin_crew_orchestrator::ChangeDelivery::StepRedone => {
                        ordin_service_api::commands::crews::ChangeDelivery::StepRedone
                    }
                },
            },
        )
    }};
    // `crews.continue`: `continue_crew` with the coordinator from the Ordin Host's `coordinator()`.
    ($api:expr, $ctx:expr, $input:expr, crews_continue) => {{
        let _ = $ctx;
        let orchestrator = $api.handle(&$api.modules.orchestrator)?;
        let host = $api.handle(&$api.modules.ordin_host)?;
        orchestrator
            .continue_crew($input.crew_run_id, host.coordinator())
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(ordin_service_api::Done {})
    }};
    // `crews.start` (Ordin Host): the person pressed **Start** on the crew plan.
    ($api:expr, $ctx:expr, $input:expr, crews_start) => {{
        let _ = $ctx;
        let host = $api.handle(&$api.modules.ordin_host)?;
        let crew_run_id = host
            .crews_start($input.crew_charter_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(::ordin_service_api::commands::crews::CrewsStartResult { crew_run_id })
    }};
    // `crews.charter` (Ordin Host, OH-WR-2): the charter of a crew plan by its id.
    // spec: ordin-desktop/components/OrdinHost#OH-WR-2
    ($api:expr, $ctx:expr, $input:expr, crews_charter) => {{
        let _ = $ctx;
        let host = $api.handle(&$api.modules.ordin_host)?;
        let charter = host
            .crews_charter($input.crew_charter_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(::ordin_service_api::commands::crews::CrewsCharterResult { charter })
    }};
    // `profile.get_document`: `current()` as `{ source: "verified" | "defaults", profile_version?,
    // document }` (OrganisationProfile.md, *Service API commands*).
    ($api:expr, $ctx:expr, $input:expr, profile_get_document) => {{
        let _ = ($ctx, $input);
        let profile = $api.handle(&$api.modules.profile)?;
        let snapshot = profile.current();
        let (source, profile_version) = match &snapshot.source {
            ordin_organisation_profile::SnapshotSource::Verified {
                profile_version, ..
            } => ("verified", Some(profile_version.clone())),
            ordin_organisation_profile::SnapshotSource::Defaults => ("defaults", None),
        };
        let mut obj = ::serde_json::Map::new();
        obj.insert(
            "source".to_owned(),
            ::serde_json::Value::String(source.to_owned()),
        );
        if let Some(version) = profile_version {
            obj.insert(
                "profile_version".to_owned(),
                ::serde_json::Value::String(version),
            );
        }
        obj.insert("document".to_owned(), $api.value(&snapshot.document)?);
        $api.restate(::serde_json::Value::Object(obj))
    }};
    // The *place* rows of the Memory Service (MemoryService.md, *Service API commands*).
    ($api:expr, $ctx:expr, $input:expr, memory_things) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .list_things(place, input.search, input.cursor)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_thing) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .get_thing(place, input.id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_used) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let recall_ids = $api.restate(input.recall_ids)?;
        let out = memory
            .memory_used(place, recall_ids)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_thing_count) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .count_thing(place, input.id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_forget_thing) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let expected = $api.restate(input.expected)?;
        let out = memory
            .forget_thing(place, input.id, expected)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-FE-1
    ($api:expr, $ctx:expr, $input:expr, memory_count_everything) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let target = $api.forget_target($input.of);
        let out = memory
            .count_everything(target)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-FE-1
    ($api:expr, $ctx:expr, $input:expr, memory_forget_everything) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let target = $api.forget_target($input.of);
        let out = memory
            .forget_everything(target)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.after_forgetting(&out.workspace_ids);
        Ok(ordin_service_api::commands::memory::EverythingForgotten {
            workspaces: out.workspaces,
            facts_removed: out.facts_removed,
            everywhere_removed: out.everywhere_removed,
            forgotten_at: out.forgotten_at,
        })
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-SB-1
    ($api:expr, $ctx:expr, $input:expr, workspaces_working_copy_item_at) => {{
        let _ = $ctx;
        let workspaces = $api.handle(&$api.modules.workspaces)?;
        let input = $input;
        let out = workspaces
            .working_copy_item_at(input.place_id, &input.path)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-SB-2
    ($api:expr, $ctx:expr, $input:expr, push_send_back) => {{
        let _ = $ctx;
        let workspaces = $api.handle(&$api.modules.workspaces)?;
        let push = $api.handle(&$api.modules.push)?;
        let input = $input;
        let item = workspaces
            .working_copy_item_at(input.place_id, &input.path)
            .await
            .map_err(|e| $api.module_error(e))?
            .ok_or_else(|| $api.refuse("WS_WORKING_COPY_ITEM_NOT_FOUND", None))?;
        let entry = workspaces
            .working_copy_entry(item.id)
            .await
            .map_err(|e| $api.module_error(e))?;
        let out = push
            .propose(ordin_push::PushProposal {
                workspace_id: entry.workspace_id,
                run_id: None,
                request: input.summary.clone(),
                items: vec![ordin_push::ProposedItem {
                    working_copy_item_id: item.id,
                    summary: input.summary,
                    change_view: None,
                }],
            })
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_same_as) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .same_as(place, input.keep, input.merge)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    // The words, conflicts, passages and the diagram (MemoryService.md amendment ADR-118, ADR-120;
    // ServiceApi.md SVC-TR-1).
    ($api:expr, $ctx:expr, $input:expr, memory_vocabulary) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .vocabulary(place)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_rename_term) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .rename_term(place, input.key, input.label)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_merge_term) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .merge_term(place, input.key, input.into)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    // Stances (MemoryService.md MEM-ST-7; ServiceApi.md SVC-ST-1).
    ($api:expr, $ctx:expr, $input:expr, memory_merge_stance) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .merge_stance(place, input.key, input.into)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_stances_not_alike) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        memory
            .stances_not_alike(place, input.a, input.b)
            .await
            .map_err(|e| $api.module_error(e))?;
        Ok(ordin_service_api::Done {})
    }};
    // Topics of things (MemoryService.md MEM-TOP-4, MEM-TOP-5; ServiceApi.md SVC-TOP-1).
    ($api:expr, $ctx:expr, $input:expr, memory_thing_topics) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .thing_topics(place)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_set_thing_topic) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let place = $api.memory_place(input.workspace_id, input.scope_id)?;
        let out = memory
            .set_thing_topic(place, input.id, input.topic)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_keep_conflict_side) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let out = memory
            .keep_conflict_side(input.keep, input.other)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_passages) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let out = memory
            .passages(input.workspace_id, input.page_id)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    ($api:expr, $ctx:expr, $input:expr, memory_diagram) => {{
        let _ = $ctx;
        let memory = $api.handle(&$api.modules.memory)?;
        let input = $input;
        let out = memory
            .diagram(input.workspace_id, input.centre)
            .await
            .map_err(|e| $api.module_error(e))?;
        $api.restate(out)
    }};
    // `localisation.list_languages`: `languages()` and `areas()` (Localisation.md, ADR-109).
    ($api:expr, $ctx:expr, $input:expr, localisation_list_languages) => {{
        let _ = ($ctx, $input);
        let localisation = $api.handle(&$api.modules.localisation)?;
        let mut obj = ::serde_json::Map::new();
        obj.insert(
            "languages".to_owned(),
            $api.value(localisation.languages())?,
        );
        obj.insert("areas".to_owned(), $api.value(localisation.areas())?);
        $api.restate(::serde_json::Value::Object(obj))
    }};
    // `localisation.get_settings`: one `active()` read with `offered()`; the language follows the
    // operating system exactly when the active locale's source is the operating system.
    // spec: ordin-desktop/components/OrdinDesktop#DSK-REC-32
    // spec: ordin-desktop/components/Localisation#LOC-REC-1
    ($api:expr, $ctx:expr, $input:expr, localisation_get_settings) => {{
        let _ = ($ctx, $input);
        let localisation = $api.handle(&$api.modules.localisation)?;
        let active = localisation.active();
        let following_operating_system =
            active.source == ordin_types::domain::LocaleSource::OperatingSystem;
        let mut obj = ::serde_json::Map::new();
        obj.insert("active".to_owned(), $api.value(&active)?);
        obj.insert("offered".to_owned(), $api.value(localisation.offered())?);
        obj.insert(
            "following_operating_system".to_owned(),
            ::serde_json::Value::Bool(following_operating_system),
        );
        $api.restate(::serde_json::Value::Object(obj))
    }};
    ($api:expr, $ctx:expr, $input:expr, brand_get) => {{
        let _ = ($ctx, $input);
        $api.brand_get()
    }};
    ($api:expr, $ctx:expr, $input:expr, app_quit) => {{
        let _ = ($ctx, $input);
        $api.app_quit()
    }};
    ($api:expr, $ctx:expr, $input:expr, app_pick_files) => {{
        let _ = ($ctx, $input);
        $api.app_pick_files().await
    }};
    ($api:expr, $ctx:expr, $input:expr, app_pick_folder) => {{
        let _ = ($ctx, $input);
        $api.app_pick_folder().await
    }};
    ($api:expr, $ctx:expr, $input:expr, settings_get) => {{
        let _ = $ctx;
        $api.settings_get($input)
    }};
    ($api:expr, $ctx:expr, $input:expr, settings_change) => {{
        let _ = $ctx;
        $api.settings_change($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_save_export) => {{
        let _ = $ctx;
        $api.files_save_export($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-EXA-1
    ($api:expr, $ctx:expr, $input:expr, files_save_exports) => {{
        let _ = $ctx;
        $api.files_save_exports($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_save_picture) => {{
        let _ = $ctx;
        $api.files_save_picture($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-DBX-1
    ($api:expr, $ctx:expr, $input:expr, dashboards_export) => {{
        let _ = $ctx;
        $api.dashboards_export($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-TW-SY-6
    ($api:expr, $ctx:expr, $input:expr, dashboards_newest_report) => {{
        let _ = $ctx;
        $api.dashboards_newest_report($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-DBX-2
    ($api:expr, $ctx:expr, $input:expr, dashboards_add_to_presentation) => {{
        let _ = $ctx;
        $api.dashboards_add_to_presentation($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-KEX-1
    ($api:expr, $ctx:expr, $input:expr, knowledge_export) => {{
        let _ = $ctx;
        $api.knowledge_export($input).await
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-CL-7
    ($api:expr, $ctx:expr, $input:expr, projects_remote_branches) => {{
        let _ = $ctx;
        $api.projects_remote_branches($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, projects_start_clone) => {{
        let _ = $ctx;
        $api.projects_start_clone($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, projects_clone_progress) => {{
        let _ = $ctx;
        $api.projects_clone_progress($input)
    }};
    ($api:expr, $ctx:expr, $input:expr, projects_cancel_clone) => {{
        let _ = $ctx;
        $api.projects_cancel_clone($input)
    }};
    ($api:expr, $ctx:expr, $input:expr, projects_clone_removal_facts) => {{
        let _ = $ctx;
        $api.projects_clone_removal_facts($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, projects_delete_downloaded_copy) => {{
        let _ = $ctx;
        $api.projects_delete_downloaded_copy($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-SSH-1
    ($api:expr, $ctx:expr, $input:expr, app_ssh_keys) => {{
        let _ = ($ctx, $input);
        $api.app_ssh_keys()
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-SSH-2
    ($api:expr, $ctx:expr, $input:expr, app_create_ssh_key) => {{
        let _ = ($ctx, $input);
        $api.app_create_ssh_key().await
    }};
    ($api:expr, $ctx:expr, $input:expr, app_choose_ssh_key) => {{
        let _ = $ctx;
        $api.app_choose_ssh_key($input)
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-SSH-3
    ($api:expr, $ctx:expr, $input:expr, app_check_ssh_key) => {{
        let _ = ($ctx, $input);
        $api.app_check_ssh_key().await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-1
    ($api:expr, $ctx:expr, $input:expr, app_install_place) => {{
        let _ = ($ctx, $input);
        $api.app_install_place()
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-2
    ($api:expr, $ctx:expr, $input:expr, app_move_to_applications) => {{
        let _ = ($ctx, $input);
        $api.app_move_to_applications().await
    }};
    ($api:expr, $ctx:expr, $input:expr, app_open_slack_link) => {{
        let _ = $ctx;
        $api.app_open_slack_link($input)
    }};
    ($api:expr, $ctx:expr, $input:expr, app_open_web_page) => {{
        let _ = $ctx;
        $api.app_open_web_page($input)
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-OL-1
    ($api:expr, $ctx:expr, $input:expr, app_open_link) => {{
        let _ = $ctx;
        $api.app_open_link($input)
    }};
    ($api:expr, $ctx:expr, $input:expr, files_show_in_folder) => {{
        let _ = $ctx;
        $api.files_show_in_folder($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_move) => {{
        let _ = $ctx;
        $api.files_move($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_create_folder) => {{
        let _ = $ctx;
        $api.files_create_folder($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_create_document) => {{
        let _ = $ctx;
        $api.files_create_document($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_rename) => {{
        let _ = $ctx;
        $api.files_rename($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_move_folder_to_bin) => {{
        let _ = $ctx;
        $api.files_move_folder_to_bin($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_restore_folder_from_bin) => {{
        let _ = $ctx;
        $api.files_restore_folder_from_bin($input).await
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MD-12
    ($api:expr, $ctx:expr, $input:expr, app_memory_models) => {{
        let _ = ($ctx, $input);
        Ok($api.handle(&$api.modules.memory_models)?.view())
    }};
    ($api:expr, $ctx:expr, $input:expr, app_download_memory_models) => {{
        let _ = ($ctx, $input);
        $api.handle(&$api.modules.memory_models)?
            .download()
            .map_err(|code| $api.own_refusal(code, false))
    }};
    ($api:expr, $ctx:expr, $input:expr, app_stop_memory_models_download) => {{
        let _ = ($ctx, $input);
        Ok($api.handle(&$api.modules.memory_models)?.stop())
    }};
    ($api:expr, $ctx:expr, $input:expr, app_agent_settings) => {{
        let _ = ($ctx, $input);
        $api.app_agent_settings().await
    }};
    ($api:expr, $ctx:expr, $input:expr, app_change_agent_setting) => {{
        let _ = $ctx;
        $api.app_change_agent_setting($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, app_decline_memory_models) => {{
        let _ = ($ctx, $input);
        Ok($api.handle(&$api.modules.memory_models)?.decline())
    }};
    // `setup.install_update`, then step 15 when it succeeded (DSK-UP-10).
    // spec: ordin-desktop/components/OrdinDesktop#DSK-UP-10
    ($api:expr, $ctx:expr, $input:expr, setup_install_update) => {{
        let _ = ($ctx, $input);
        let setup = $api.handle(&$api.modules.setup)?;
        setup
            .install_update()
            .await
            .map_err(|e| $api.module_error(e))?;
        if let Some(shell) = &$api.modules.shell {
            shell.quit(QuitTrigger::Update);
        }
        Ok(ordin_service_api::Done {})
    }};
    // spec: ordin-desktop/components/OrdinDesktop#DSK-CHO-2
    ($api:expr, $ctx:expr, $input:expr, setup_choose_harness) => {{
        let _ = $ctx;
        $api.setup_choose_harness($input).await
    }};
    // The rows whose owner takes an argument the program fills (SVC-R1-1).
    ($api:expr, $ctx:expr, $input:expr, agents_installed_files) => {{
        let _ = $ctx;
        $api.agents_installed_files($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, agents_installed_file) => {{
        let _ = $ctx;
        $api.agents_installed_file($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, agents_part_page) => {{
        let _ = $ctx;
        $api.agents_part_page($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, checker_check_installed) => {{
        let _ = $ctx;
        $api.checker_check_installed($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, checker_check_library_item) => {{
        let _ = $ctx;
        $api.checker_check_library_item($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, identity_sign_in) => {{
        let _ = $ctx;
        $api.identity_sign_in($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, identity_sign_in_wait) => {{
        let _ = $ctx;
        $api.identity_sign_in_wait($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, identity_save_mail_password) => {{
        let _ = $ctx;
        $api.identity_save_mail_password($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, identity_save_gitlab_token) => {{
        let _ = $ctx;
        $api.identity_save_gitlab_token($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, identity_save_github_token) => {{
        let _ = $ctx;
        $api.identity_save_github_token($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, confluence_publish_checked) => {{
        let _ = $ctx;
        $api.confluence_publish_checked($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_save_edit) => {{
        let _ = $ctx;
        $api.files_save_edit($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, identity_import_client_certificate) => {{
        let _ = ($ctx, $input);
        $api.identity_import_client_certificate().await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_read_version) => {{
        let _ = $ctx;
        $api.files_read_version($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_download) => {{
        let _ = $ctx;
        let input = $input;
        $api.files_download(input.place_id, &input.path).await
    }};
    ($api:expr, $ctx:expr, $input:expr, files_save_copy) => {{
        let _ = $ctx;
        $api.files_save_copy($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, diagnostics_support_export) => {{
        let _ = $ctx;
        $api.diagnostics_support_export($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, diagnostics_clear_logs) => {{
        let _ = ($ctx, $input);
        $api.diagnostics_clear_logs().await
    }};
    ($api:expr, $ctx:expr, $input:expr, workspaces_tree) => {{
        let _ = $ctx;
        $api.workspaces_tree($input.workspace_id).await
    }};
    // The `team_knowledge.*` commands (DSK-TW-3), in `service_api/team.rs`.
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_status) => {{
        let _ = $ctx;
        $api.tk_status($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_candidate_links) => {{
        let _ = $ctx;
        $api.tk_candidate_links($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_turn_on) => {{
        let _ = $ctx;
        $api.tk_turn_on($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_turn_off) => {{
        let _ = $ctx;
        $api.tk_turn_off($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_check_now) => {{
        let _ = $ctx;
        $api.tk_check_now($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_get) => {{
        let _ = $ctx;
        $api.tk_get($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_share) => {{
        let _ = $ctx;
        $api.tk_share($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_workspace_share_preview) => {{
        let _ = $ctx;
        $api.tk_workspace_share_preview($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_share_workspace) => {{
        let _ = $ctx;
        $api.tk_share_workspace($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_workspace_open_preview) => {{
        let _ = $ctx;
        $api.tk_workspace_open_preview($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_open_workspace) => {{
        let _ = $ctx;
        $api.tk_open_workspace($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_start_workspace) => {{
        let _ = $ctx;
        $api.tk_start_workspace($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_pending_grants) => {{
        let _ = $ctx;
        $api.tk_pending_grants($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_allow_grant) => {{
        let _ = $ctx;
        $api.tk_allow_grant($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_decline_grant) => {{
        let _ = $ctx;
        $api.tk_decline_grant($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_activity) => {{
        let _ = $ctx;
        $api.tk_activity($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_results_choices) => {{
        let _ = $ctx;
        $api.tk_results_choices($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_set_results_place) => {{
        let _ = $ctx;
        $api.tk_set_results_place($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_leave_workspace) => {{
        let _ = $ctx;
        $api.tk_leave_workspace($input).await
    }};
    // DSK-TW-SY-3 (ADR-141).
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_sync_now) => {{
        let _ = $ctx;
        $api.tk_sync_now($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_pause_sync) => {{
        let _ = $ctx;
        $api.tk_pause_sync($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_resume_sync) => {{
        let _ = $ctx;
        $api.tk_resume_sync($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_keep_in_step) => {{
        let _ = $ctx;
        $api.tk_keep_in_step($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_copy_folder) => {{
        let _ = $ctx;
        $api.tk_copy_folder($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_minutes_shared) => {{
        let _ = $ctx;
        $api.tk_minutes_shared($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_share_minutes) => {{
        let _ = $ctx;
        $api.tk_share_minutes($input).await
    }};
    // The `minutes.*` commands (DSK-MIN-1 to DSK-MIN-5), in `service_api/minutes.rs`.
    ($api:expr, $ctx:expr, $input:expr, minutes_status) => {{
        let _ = $ctx;
        $api.min_status($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_list) => {{
        let _ = $ctx;
        $api.min_list($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_get) => {{
        let _ = $ctx;
        $api.min_get($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_transcript) => {{
        let _ = $ctx;
        $api.min_transcript($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_save_edit) => {{
        let _ = $ctx;
        $api.min_save_edit($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_remove) => {{
        let _ = $ctx;
        $api.min_remove($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_import) => {{
        let _ = $ctx;
        $api.min_import($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_jobs) => {{
        let _ = $ctx;
        $api.min_jobs($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_cancel_job) => {{
        let _ = $ctx;
        $api.min_cancel_job($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_retry) => {{
        let _ = $ctx;
        $api.min_retry($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_give_model_consent) => {{
        let _ = ($ctx, $input);
        $api.min_give_model_consent().await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_remove_model) => {{
        let _ = ($ctx, $input);
        $api.min_remove_model().await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_accept_notice) => {{
        let _ = ($ctx, $input);
        $api.min_accept_notice().await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_change_settings) => {{
        let _ = $ctx;
        $api.min_change_settings($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_record) => {{
        let _ = $ctx;
        $api.min_record($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_stop) => {{
        let _ = $ctx;
        $api.min_stop($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_open_obs) => {{
        let _ = ($ctx, $input);
        $api.min_open_obs().await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_save_obs_password) => {{
        let _ = $ctx;
        $api.min_save_obs_password($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_delete_recording) => {{
        let _ = $ctx;
        $api.min_delete_recording($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, minutes_export) => {{
        let _ = $ctx;
        $api.min_export($input).await
    }};
    // The `leanix.*` commands (SVC-LX-1, SVC-LX-2; DSK-LX-1 step 4), in `service_api/leanix.rs`.
    ($api:expr, $ctx:expr, $input:expr, leanix_status) => {{
        let _ = ($ctx, $input);
        $api.lx_status().await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_connect) => {{
        let _ = $ctx;
        $api.lx_connect($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_sign_in_again) => {{
        let _ = ($ctx, $input);
        $api.lx_sign_in_again().await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_disconnect) => {{
        let _ = ($ctx, $input);
        $api.lx_disconnect().await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_set_access) => {{
        let _ = $ctx;
        $api.lx_set_access($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_access) => {{
        let _ = $ctx;
        $api.lx_access($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_changes) => {{
        let _ = $ctx;
        $api.lx_changes($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, leanix_try_again) => {{
        let _ = $ctx;
        $api.lx_try_again($input).await
    }};
    // The agent builder's rows and the return to Ordin (SVC-AB-1, SVC-AB-2), in
    // `service_api/builder.rs`.
    ($api:expr, $ctx:expr, $input:expr, authoring_descriptions) => {{
        let _ = $ctx;
        $api.ab_descriptions($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, authoring_description) => {{
        let _ = $ctx;
        $api.ab_description($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, authoring_builder_runs) => {{
        let _ = $ctx;
        $api.ab_builder_runs($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, authoring_builder_run) => {{
        let _ = $ctx;
        $api.ab_builder_run($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, authoring_waive) => {{
        let _ = $ctx;
        $api.ab_waive($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, authoring_accept_proposal) => {{
        let _ = $ctx;
        $api.ab_accept_proposal($input).await
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-7
    ($api:expr, $ctx:expr, $input:expr, authoring_save_description) => {{
        let _ = $ctx;
        $api.ab_save_description($input).await
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-8
    ($api:expr, $ctx:expr, $input:expr, authoring_add_to_my_agents) => {{
        let _ = $ctx;
        $api.ab_add_to_my_agents($input).await
    }};
    // spec: ordin-desktop/components/ServiceApi#SVC-AB-10
    ($api:expr, $ctx:expr, $input:expr, authoring_show_run_folder) => {{
        let _ = $ctx;
        $api.ab_show_run_folder($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, ordin_return_to_ordin) => {{
        let _ = $ctx;
        $api.ab_return_to_ordin($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, ordin_held_conversation) => {{
        let _ = $ctx;
        $api.ab_held_conversation($input)
    }};
    // The desktop's three `team.*` commands (SVC-TS-1), in `service_api/team_carrier.rs`.
    ($api:expr, $ctx:expr, $input:expr, team_carrier) => {{
        let _ = $ctx;
        $api.tc_carrier($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_move) => {{
        let _ = $ctx;
        $api.tc_move($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_open_from_server) => {{
        let _ = $ctx;
        $api.tc_open_from_server($input).await
    }};
    // The `register.*` commands (SVC-RG-1; DSK-RG-1), in `service_api/register.rs`.
    ($api:expr, $ctx:expr, $input:expr, register_status) => {{
        let _ = $ctx;
        $api.rg_status($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_search) => {{
        let _ = $ctx;
        $api.rg_search($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_get) => {{
        let _ = $ctx;
        $api.rg_get($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_neighbours) => {{
        let _ = $ctx;
        $api.rg_neighbours($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_history) => {{
        let _ = $ctx;
        $api.rg_history($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_report) => {{
        let _ = $ctx;
        $api.rg_report($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_declarations) => {{
        let _ = $ctx;
        $api.rg_declarations($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_upsert_element) => {{
        let _ = $ctx;
        $api.rg_upsert_element($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_upsert_relation) => {{
        let _ = $ctx;
        $api.rg_upsert_relation($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_delete) => {{
        let _ = $ctx;
        $api.rg_delete($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_declare_field) => {{
        let _ = $ctx;
        $api.rg_declare_field($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_resolve) => {{
        let _ = $ctx;
        $api.rg_resolve($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_connect_team) => {{
        let _ = $ctx;
        $api.rg_connect_team($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_publish) => {{
        let _ = $ctx;
        $api.rg_publish($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_pull) => {{
        let _ = $ctx;
        $api.rg_pull($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_set_access) => {{
        let _ = $ctx;
        $api.rg_set_access($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_access) => {{
        let _ = $ctx;
        $api.rg_access($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_list_planning) => {{
        let _ = $ctx;
        $api.rg_list_planning($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_get_planning) => {{
        let _ = $ctx;
        $api.rg_get_planning($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_upsert_planning) => {{
        let _ = $ctx;
        $api.rg_upsert_planning($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_resolve_planning) => {{
        let _ = $ctx;
        $api.rg_resolve_planning($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_export) => {{
        let _ = $ctx;
        $api.rg_export($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_read_import) => {{
        let _ = $ctx;
        $api.rg_read_import($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_apply_import) => {{
        let _ = $ctx;
        $api.rg_apply_import($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_leanix_choices) => {{
        let _ = $ctx;
        $api.rg_leanix_choices($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_leanix_read) => {{
        let _ = $ctx;
        $api.rg_leanix_read($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_leanix_progress) => {{
        let _ = $ctx;
        $api.rg_leanix_progress($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_leanix_stop) => {{
        let _ = $ctx;
        $api.rg_leanix_stop($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_leanix_apply) => {{
        let _ = $ctx;
        $api.rg_leanix_apply($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_count_deletion) => {{
        let _ = $ctx;
        $api.rg_count_deletion($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_delete_many) => {{
        let _ = $ctx;
        $api.rg_delete_many($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_field_use) => {{
        let _ = $ctx;
        $api.rg_field_use($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_remove_field) => {{
        let _ = $ctx;
        $api.rg_remove_field($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_save_pdf) => {{
        let _ = $ctx;
        $api.rg_save_pdf($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_list) => {{
        let _ = $ctx;
        $api.rg_list($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_create) => {{
        let _ = $ctx;
        $api.rg_create($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_rename) => {{
        let _ = $ctx;
        $api.rg_rename($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_contents) => {{
        let _ = $ctx;
        $api.rg_contents($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_delete_register) => {{
        let _ = $ctx;
        $api.rg_delete_register($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_workspace) => {{
        let _ = $ctx;
        $api.rg_workspace($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_set_workspace) => {{
        let _ = $ctx;
        $api.rg_set_workspace($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_copy) => {{
        let _ = $ctx;
        $api.rg_copy($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_confirm_deletion) => {{
        let _ = $ctx;
        $api.rg_confirm_deletion($input).await
    }};
    // A register shared through a repository (SVC-RG-13).
    ($api:expr, $ctx:expr, $input:expr, register_look_at_folder) => {{
        let _ = $ctx;
        $api.rg_look_at_folder($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_connect_folder) => {{
        let _ = $ctx;
        $api.rg_connect_folder($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_stop_sharing) => {{
        let _ = $ctx;
        $api.rg_stop_sharing($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_check_shared) => {{
        let _ = $ctx;
        $api.rg_check_shared($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_left_out) => {{
        let _ = $ctx;
        $api.rg_left_out($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, register_open_shared) => {{
        let _ = $ctx;
        $api.rg_open_shared($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_accept_register) => {{
        let _ = $ctx;
        $api.tk_accept_register($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, team_knowledge_decline_register) => {{
        let _ = $ctx;
        $api.tk_decline_register($input).await
    }};
    ($api:expr, $ctx:expr, $input:expr, $other:ident) => {{
        delegate!($api, $ctx, $input, $other)
    }};
}

macro_rules! desktop_methods {
    ($( ($module:ident, $verb:ident, $method:ident, $input:ty, $result:ty, $scope:ident, $effect:ident); )*) => {
        #[async_trait::async_trait]
        impl ServiceApi for DesktopServiceApi {
            $(
                async fn $method(
                    &self,
                    ctx: &CallContext,
                    input: $input,
                ) -> Result<$result, ServiceError> {
                    answer!(self, ctx, input, $method)
                }
            )*

            // spec: ordin-desktop/components/OrdinDesktop#DSK-UP-7
            fn groups(&self) -> &'static [&'static str] {
                crate::groups::groups()
            }
        }
    };
}

ordin_service_api::for_each_command!(desktop_methods);
