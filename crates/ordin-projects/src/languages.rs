//! Language plug-ins (ADR-024, ADR-055; Internal Logic 9.1, 9.2).

use ordin_types::domain::{
    LanguagePlugin, LanguagePluginSource, LanguagePluginStatus, ServerFound,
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
