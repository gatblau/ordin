//! Language plug-ins (ADR-024, ADR-055; Internal Logic 9.1, 9.2).

use std::collections::VecDeque;

use ordin_types::domain::{
    LanguageHelperHealth, LanguageHelperProblem, LanguageHelperState, LanguagePlugin,
    LanguagePluginSource, LanguagePluginStatus, ServerFound,
};
use ordin_types::LanguagePluginId;
use serde_json::json;

use crate::error::ProjectError;
use crate::lsp::InstanceKey;
use crate::service::{lock, ProjectService};
use crate::store;
use crate::types::{ProjectSettings, ServerPin};

/// The languages with a server (PRJ-LSF-1). Java stays in the list of languages (ADR-024) and is not
/// offered.
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-1
pub(crate) const OFFERED_LANGUAGES: [&str; 3] = ["go", "rust", "typescript"];

pub(crate) fn offered(language: &str) -> bool {
    OFFERED_LANGUAGES.contains(&language)
}

/// The last outcome of looking for a language's server since Ordin started (PRJ-LSF-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ServerOutcome {
    Found(ServerFound),
    /// The message id naming the install command (PRJ-LSF-3).
    Missing(String),
}

/// PRJ-LSF-3: the Setup Assistant's code mapped to this crate's error, with the message id kept
/// for the screens when the server is not on this computer. A code the table does not name (the
/// Setup Assistant not built yet) is `PROJ_LSP_UNAVAILABLE`.
// spec: ordin-desktop/components/ProjectService#PRJ-LSF-3
pub(crate) fn server_failure(language: &str, code: &str) -> (ProjectError, Option<String>) {
    match code {
        "SETUP_LANGUAGE_SERVER_NOT_FOUND" => (
            ProjectError::ServerNotFound,
            Some(format!("setup-language-server-missing-{language}")),
        ),
        "SETUP_LANGUAGE_SERVER_PATH_INVALID" => (ProjectError::ServerPathInvalid, None),
        "SETUP_LANGUAGE_SERVER_UNTESTED" => {
            (ProjectError::ServerCheckFailed { retryable: false }, None)
        }
        "SETUP_LANGUAGE_SERVER_CHECK_FAILED" => {
            (ProjectError::ServerCheckFailed { retryable: true }, None)
        }
        "SETUP_LANGUAGE_SERVER_NOT_APPROVED" => (ProjectError::LanguageNotOffered, None),
        _ => (ProjectError::LspUnavailable, None),
    }
}

/// PRJ-LHC-4: the install lines kept.
const INSTALL_LINES_KEPT: usize = 20;

/// An install running, or ended and not yet shown (PRJ-LHC-3, PRJ-LHC-4).
#[derive(Debug, Clone, Default)]
pub(crate) struct HelperInstall {
    pub running: bool,
    pub lines: VecDeque<String>,
    pub failed: Option<bool>,
}

fn health_of(language: &str, state: LanguageHelperState) -> LanguageHelperHealth {
    LanguageHelperHealth {
        language: language.to_owned(),
        state,
        version: None,
        source: None,
        answer_ms: None,
        problem: None,
        toolchain_page: None,
        install_lines: Vec::new(),
        install_failed: None,
    }
}

fn problem(language: &str, why: LanguageHelperProblem) -> LanguageHelperHealth {
    LanguageHelperHealth {
        problem: Some(why),
        ..health_of(language, LanguageHelperState::NotWorking)
    }
}

fn installing(language: &str, install: &HelperInstall) -> LanguageHelperHealth {
    LanguageHelperHealth {
        install_lines: install.lines.iter().cloned().collect(),
        ..health_of(language, LanguageHelperState::Installing)
    }
}

/// SetupAssistant.md SET-LSI-1: the toolchain's download page, a `WebPage` value.
fn toolchain_page(language: &str) -> Option<&'static str> {
    match language {
        "go" => Some("go_download"),
        "rust" => Some("rustup_install"),
        "typescript" => Some("node_download"),
        _ => None,
    }
}

/// The longest program path kept (PRJ-LSF-4).
const SERVER_PATH_MAX_BYTES: usize = 4096;

/// The server a plug-in runs: the chosen one, else the default.
pub(crate) fn server_of(plugin: &LanguagePlugin) -> &str {
    plugin
        .chosen_server
        .as_deref()
        .unwrap_or(&plugin.default_server)
}

/// The pin of the plug-in's server in the current settings.
pub(crate) fn pin_of(settings: &ProjectSettings, plugin: &LanguagePlugin) -> Option<ServerPin> {
    let wanted = server_of(plugin);
    settings
        .language_servers
        .get(&plugin.language)?
        .approved
        .iter()
        .find(|pin| pin.name == wanted)
        .cloned()
}

impl ProjectService {
    /// Internal Logic 9.1.
    // spec: ordin-desktop/components/ProjectService#SA-CLOSE-02
    // spec: ordin-desktop/components/ProjectService#ADR-055
    pub(crate) async fn reconcile_languages(&self) -> Result<(), ProjectError> {
        let settings = self.current_settings();
        let plugins = store::plugins(&self.pool).await?;
        for (language, servers) in &settings.language_servers {
            // spec: ordin-desktop/components/ProjectService#PRJ-LSF-1
            if !offered(language) {
                continue;
            }
            let names: Vec<String> = servers.approved.iter().map(|p| p.name.clone()).collect();
            match plugins.iter().find(|p| &p.language == language) {
                Some(found) => {
                    let mut plugin = found.clone();
                    plugin.approved_servers = names.clone();
                    plugin.default_server = servers.default.clone();
                    if plugin
                        .chosen_server
                        .as_ref()
                        .is_some_and(|chosen| !names.contains(chosen))
                    {
                        plugin.chosen_server = None;
                    }
                    if plugin.status == LanguagePluginStatus::Removed {
                        plugin.status = LanguagePluginStatus::Available;
                    }
                    plugin.pinned_version = pin_of(&settings, &plugin).map(|pin| pin.version);
                    store::update_plugin(&self.pool, &plugin).await?;
                }
                None => {
                    let mut plugin = LanguagePlugin {
                        id: LanguagePluginId::new(),
                        language: language.clone(),
                        approved_servers: names,
                        default_server: servers.default.clone(),
                        chosen_server: None,
                        pinned_version: None,
                        source: LanguagePluginSource::OrganisationProfile,
                        enabled: true,
                        server_settings: json!({}),
                        status: LanguagePluginStatus::Available,
                        server_path: None,
                        server_found: None,
                        server_missing: None,
                    };
                    plugin.pinned_version = pin_of(&settings, &plugin).map(|pin| pin.version);
                    store::insert_plugin(&self.pool, &plugin).await?;
                }
            }
        }
        for plugin in plugins {
            if (!settings.language_servers.contains_key(&plugin.language)
                || !offered(&plugin.language))
                && plugin.status != LanguagePluginStatus::Removed
            {
                let mut withdrawn = plugin;
                withdrawn.status = LanguagePluginStatus::Removed;
                store::update_plugin(&self.pool, &withdrawn).await?;
            }
        }
        Ok(())
    }

    /// The offered languages' plug-ins, each with the last outcome of looking for its server
    /// (PRJ-LSF-1, PRJ-LSF-5).
    // spec: ordin-desktop/components/ProjectService#PRJ-LSF-5
    pub async fn language_plugins(&self) -> Result<Vec<LanguagePlugin>, ProjectError> {
        let plugins = store::plugins(&self.pool).await?;
        let outcomes = lock(&self.server_outcomes).clone();
        Ok(plugins
            .into_iter()
            .filter(|plugin| offered(&plugin.language))
            .map(|mut plugin| {
                match outcomes.get(&plugin.language) {
                    Some(ServerOutcome::Found(found)) => plugin.server_found = Some(found.clone()),
                    Some(ServerOutcome::Missing(id)) => plugin.server_missing = Some(id.clone()),
                    None => {}
                }
                plugin
            })
            .collect())
    }

    /// Keeps the outcome of looking for `language`'s server; `None` forgets it (PRJ-LSF-5).
    pub(crate) fn keep_server_outcome(&self, language: &str, outcome: Option<ServerOutcome>) {
        let mut outcomes = lock(&self.server_outcomes);
        match outcome {
            Some(outcome) => {
                outcomes.insert(language.to_owned(), outcome);
            }
            None => {
                outcomes.remove(language);
            }
        }
    }

    /// Sets or clears the program file of a language's server (ADR-131). The file is checked when
    /// the server next starts, not here.
    // spec: ordin-desktop/components/ProjectService#PRJ-LSF-4
    pub async fn set_language_server_path(
        &self,
        language: &str,
        path: Option<String>,
    ) -> Result<LanguagePlugin, ProjectError> {
        let mut plugin = store::plugin(&self.pool, language)
            .await?
            .filter(|p| offered(language) && p.status != LanguagePluginStatus::Removed)
            .ok_or(ProjectError::LanguageNotOffered)?;
        let path = path.map(|p| p.trim().to_owned()).filter(|p| !p.is_empty());
        if let Some(given) = &path {
            if !std::path::Path::new(given).is_absolute()
                || given.len() > SERVER_PATH_MAX_BYTES
                || given.contains('\0')
            {
                return Err(ProjectError::ServerPathInvalid);
            }
        }
        plugin.server_path = path;
        store::update_plugin(&self.pool, &plugin).await?;
        self.stop_language_instances(language).await;
        self.keep_server_outcome(language, None);
        self.record(
            "language_server_path_set",
            None,
            None,
            "The engineer set where a language server is.",
            json!({ "language": language, "set": plugin.server_path.is_some() }),
        )
        .await;
        Ok(plugin)
    }

    /// Internal Logic 9.2. Invalid JSON is refused and nothing is saved (ADR-055).
    // spec: ordin-desktop/components/ProjectService#ADR-055
    pub async fn configure_language(
        &self,
        language: &str,
        chosen_server: Option<String>,
        enabled: bool,
        server_settings: serde_json::Value,
    ) -> Result<LanguagePlugin, ProjectError> {
        let size = serde_json::to_vec(&server_settings)
            .map_err(|_| ProjectError::Invalid("LANG_SETTINGS_INVALID"))?
            .len();
        if !server_settings.is_object() || size > crate::MAX_SERVER_SETTINGS_BYTES {
            return Err(ProjectError::Invalid("LANG_SETTINGS_INVALID"));
        }
        // spec: ordin-desktop/components/ProjectService#PRJ-LSF-1
        if !offered(language) {
            return Err(ProjectError::LanguageNotOffered);
        }
        // A language the profile never offered, or withdrew, has no approved server.
        let mut plugin = store::plugin(&self.pool, language)
            .await?
            .filter(|p| p.status != LanguagePluginStatus::Removed)
            .ok_or(ProjectError::Invalid("LANG_SERVER_NOT_APPROVED"))?;
        if chosen_server
            .as_ref()
            .is_some_and(|chosen| !plugin.approved_servers.contains(chosen))
        {
            return Err(ProjectError::Invalid("LANG_SERVER_NOT_APPROVED"));
        }
        plugin.chosen_server = chosen_server;
        plugin.enabled = enabled;
        plugin.server_settings = server_settings.clone();
        plugin.pinned_version = pin_of(&self.current_settings(), &plugin).map(|pin| pin.version);
        if plugin.status == LanguagePluginStatus::Available {
            plugin.status = LanguagePluginStatus::Added;
        }
        store::update_plugin(&self.pool, &plugin).await?;
        if enabled {
            self.configure_running(language, &server_settings);
        } else {
            self.stop_language_instances(language).await;
        }
        self.record(
            "language_configured",
            None,
            None,
            "The engineer configured a language server.",
            json!({ "language": language, "enabled": enabled }),
        )
        .await;
        Ok(plugin)
    }

    /// Settings › Code's health of `language`'s helper (PRJ-LHC-1 to PRJ-LHC-4).
    // spec: ordin-desktop/components/ProjectService#PRJ-LHC-1
    // spec: ordin-desktop/components/ProjectService#PRJ-LHC-8
    pub async fn check_language_helper(
        &self,
        language: &str,
    ) -> Result<LanguageHelperHealth, ProjectError> {
        let plugin = self.offered_plugin(language).await?;
        // Step 1: an install is running.
        if let Some(running) = self.install_running(language) {
            return Ok(running);
        }
        // spec: ordin-desktop/components/ProjectService#PRJ-LHC-4
        let ended = lock(&self.helper_installs).remove(language);
        let mut health = if !plugin.enabled {
            // Step 2: off.
            health_of(language, LanguageHelperState::Off)
        } else {
            self.helper_health(&plugin).await
        };
        if let Some(ended) = ended {
            health.install_failed = ended.failed;
            health.install_lines = ended.lines.into_iter().collect();
        }
        crate::log::language_helper_checked(
            language,
            health.state,
            health.problem,
            health.answer_ms,
        );
        Ok(health)
    }

    /// Step 3 and step 4 of PRJ-LHC-1 for an enabled plug-in.
    async fn helper_health(&self, plugin: &LanguagePlugin) -> LanguageHelperHealth {
        let language = plugin.language.as_str();
        let Some(pin) = pin_of(&self.current_settings(), plugin) else {
            return problem(language, LanguageHelperProblem::NoAnswer);
        };
        let set_path = plugin.server_path.as_deref().map(std::path::Path::new);
        let found = match self.installer.ensure(language, &pin, set_path).await {
            Ok(launch) => launch,
            Err(code) => {
                let (_, missing) = server_failure(language, &code);
                self.keep_server_outcome(language, missing.map(ServerOutcome::Missing));
                return match code.as_str() {
                    "SETUP_LANGUAGE_SERVER_NOT_FOUND" => self.not_found(language).await,
                    "SETUP_LANGUAGE_SERVER_PATH_INVALID" => {
                        problem(language, LanguageHelperProblem::PathInvalid)
                    }
                    "SETUP_LANGUAGE_SERVER_CHECK_FAILED" => {
                        problem(language, LanguageHelperProblem::VersionUnreadable)
                    }
                    "SETUP_LANGUAGE_SERVER_UNTESTED" => {
                        problem(language, LanguageHelperProblem::VersionUntested)
                    }
                    _ => problem(language, LanguageHelperProblem::NoAnswer),
                };
            }
        };
        // Step 4: start it on an empty folder of Ordin's own, time the answer, stop it.
        // spec: ordin-desktop/components/ProjectService#PRJ-LHC-2
        let folder = std::env::temp_dir().join(format!(
            "ordin-helper-check-{}",
            uuid::Uuid::now_v7().simple()
        ));
        if std::fs::create_dir_all(&folder).is_err() {
            return problem(language, LanguageHelperProblem::NoAnswer);
        }
        // spec: ordin-desktop/components/ProjectService#PRJ-LHC-9
        if language == "typescript"
            && crate::lsp::tsserver_choice(&folder, &found.program) == crate::lsp::TsServer::Missing
        {
            let _ = std::fs::remove_dir_all(&folder);
            return problem(language, LanguageHelperProblem::TypescriptMissing);
        }
        let key = InstanceKey::Check(language.to_owned());
        let started = std::time::Instant::now();
        let answered = {
            let _start = self.lsp.starts.lock().await;
            self.start_locked(key.clone(), &folder, language).await
        };
        let answer_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.stop_instance(&key).await;
        let _ = std::fs::remove_dir_all(&folder);
        match answered {
            Ok(_) => LanguageHelperHealth {
                version: Some(found.version),
                source: Some(found.source),
                answer_ms: Some(answer_ms),
                ..health_of(language, LanguageHelperState::Ready)
            },
            Err(_) => problem(language, LanguageHelperProblem::NoAnswer),
        }
    }

    /// Not installed when the toolchain is here, else can't install yet (PRJ-LHC-1 step 3).
    async fn not_found(&self, language: &str) -> LanguageHelperHealth {
        if self.installer.toolchain(language).await {
            health_of(language, LanguageHelperState::NotInstalled)
        } else {
            LanguageHelperHealth {
                toolchain_page: toolchain_page(language).map(str::to_owned),
                ..health_of(language, LanguageHelperState::CannotInstall)
            }
        }
    }

    /// Installs `language`'s helper in the background with the person's own toolchain (PRJ-LHC-3).
    // spec: ordin-desktop/components/ProjectService#PRJ-LHC-3
    // spec: ordin-desktop/components/ProjectService#PRJ-LHC-5
    // spec: ordin-desktop/components/ProjectService#PRJ-LHC-7
    pub async fn install_language_helper(
        &self,
        language: &str,
    ) -> Result<LanguageHelperHealth, ProjectError> {
        self.offered_plugin(language).await?;
        if let Some(running) = self.install_running(language) {
            return Ok(running);
        }
        if !self.installer.toolchain(language).await {
            return Ok(self.not_found(language).await);
        }
        {
            let mut installs = lock(&self.helper_installs);
            if let Some(running) = installs.get(language).filter(|i| i.running) {
                return Ok(installing(language, running));
            }
            installs.insert(
                language.to_owned(),
                HelperInstall {
                    running: true,
                    ..HelperInstall::default()
                },
            );
        }
        let Some(me) = self.me.upgrade() else {
            return Err(ProjectError::LspUnavailable);
        };
        let answer = self
            .install_running(language)
            .unwrap_or_else(|| health_of(language, LanguageHelperState::Installing));
        let language = language.to_owned();
        tokio::spawn(async move {
            let installs = me.helper_installs.clone();
            let key = language.clone();
            let sink = move |text: String| {
                if let Some(install) = lock(&installs).get_mut(&key) {
                    if install.lines.len() == INSTALL_LINES_KEPT {
                        install.lines.pop_front();
                    }
                    install.lines.push_back(text);
                }
            };
            let outcome = me.installer.install(&language, &sink).await;
            me.keep_server_outcome(&language, None);
            let failed = outcome.is_err();
            if let Some(install) = lock(&me.helper_installs).get_mut(&language) {
                install.running = false;
                install.failed = Some(failed);
            }
            me.record(
                "language_helper_installed",
                None,
                None,
                "A language helper was installed with the person's own tools.",
                json!({
                    "language": language,
                    "outcome": if failed { "failed" } else { "installed" },
                }),
            )
            .await;
        });
        Ok(answer)
    }

    fn install_running(&self, language: &str) -> Option<LanguageHelperHealth> {
        lock(&self.helper_installs)
            .get(language)
            .filter(|install| install.running)
            .map(|install| installing(language, install))
    }

    async fn offered_plugin(&self, language: &str) -> Result<LanguagePlugin, ProjectError> {
        if !offered(language) {
            return Err(ProjectError::LanguageNotOffered);
        }
        store::plugin(&self.pool, language)
            .await?
            .filter(|p| p.status != LanguagePluginStatus::Removed)
            .ok_or(ProjectError::LanguageNotOffered)
    }

    /// Stops the language's editor instances and starts them again, and answers how many editor
    /// instances were started again: 0 when no file of the language was open, so nothing ran. A server
    /// not found or not accepted fails as PRJ-LSF-3 maps it; the next file opened tries again.
    // spec: ordin-desktop/components/ProjectService#PRJ-LSF-7
    pub async fn restart_language_server(&self, language: &str) -> Result<u32, ProjectError> {
        let running = self.stop_language_instances(language).await;
        let mut restarted = 0u32;
        for (key, root) in running {
            if matches!(key, InstanceKey::Editor(..)) {
                self.instance(key, &root, language).await?;
                restarted += 1;
            }
        }
        Ok(restarted)
    }
}
