//! Row 3.44 behind `authoring` (plan 44 FU-007): the program's side of the Authoring Service — the
//! workspace's results folder (`ResultsFolders`), the builder reviewer's run over the Ordin Host
//! (`ReviewerRuns`, OrdinHost.md OH-DC-8), the Checker over a round's parts (`PartChecks`), and the
//! registration of the agent builder's instances with the `authoring` tool provider.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ordin_agent_model::{
    read_tree, render_part, ModelPart, PartKind, PartSource, RepositoryRef, Resolution,
    SourceScope, VocabularySet,
};
use ordin_authoring::{
    AuthoringError, AuthoringToolProvider, BuilderRuns, CheckFailure, Interviews, PartChecks,
    ResultsFolders, ReviewerRuns, StartingVocabulary,
};
use ordin_catalogue::CatalogueService;
use ordin_checker::{Checker, Severity};
use ordin_files::FileService;
use ordin_host::{OrdinHost, ReviewerRunRequest};
use ordin_package_catalogue::PackageCatalogue;
use ordin_types::{RunId, WorkspaceId};
use ordin_workspaces::{WorkspaceListFilter, WorkspaceService};

/// The agent builder's WorkspaceProfile identifier in the bundled catalogue (AuthoringService.md
/// AB-23; `ordin-agents` `workspaces/agent-builder/`).
pub const AGENT_BUILDER_IDENTIFIER: &str = "urn:ordin:default:workspaces:agent-builder";

/// The bundled catalogue's Vocabulary parts a built profile cites: its categories and its audience
/// roles (AuthoringService.md AB-15a).
pub const STARTING_VOCABULARY: [&str; 2] = [
    "urn:ordin:default:vocabulary:category",
    "urn:ordin:default:vocabulary:audience-role",
];

/// `StartingVocabulary` over the Catalogue Service's bundled catalogue: each part is rendered back to
/// its file and read as the Agent Model reads a tree. A part the catalogue does not hold is left out;
/// the write then refuses a profile that cites its axis.
// spec: ordin-desktop/components/AuthoringService#AB-15a
pub struct DesktopStartingVocabulary {
    pub catalogue: Arc<CatalogueService>,
}

#[async_trait::async_trait]
impl StartingVocabulary for DesktopStartingVocabulary {
    async fn parts(&self) -> Result<Vec<ModelPart>, AuthoringError> {
        let scope = SourceScope {
            home: RepositoryRef::Bundled,
            profile: Vec::new(),
            include_bundled: true,
        };
        let mut out = Vec::new();
        for id in STARTING_VOCABULARY {
            let found = self
                .catalogue
                .resolve(&scope, PartKind::Vocabulary, id, None)
                .await
                .map_err(|_| AuthoringError::StoreFailed)?;
            let Resolution::Found(sourced) = found else {
                continue;
            };
            let file = render_part(PartKind::Vocabulary, &sourced.manifest, None)
                .map_err(|_| AuthoringError::StoreFailed)?;
            let files = std::collections::BTreeMap::from([(file.path, file.content)]);
            out.extend(read_tree(&files, &VocabularySet::default()).parts);
        }
        Ok(out)
    }
}

/// The Authoring Service's three handles, kept for the Service API.
#[derive(Clone)]
pub struct AuthoringModules {
    pub interviews: Arc<Interviews>,
    pub runs: Arc<BuilderRuns>,
    pub provider: Arc<AuthoringToolProvider>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// `ResultsFolders` over the Workspace Service and the File Service. The trait is synchronous and
/// both services answer asynchronously, so the folders are read ahead: for every active workspace at
/// start, and again for a workspace each time it is opened.
// A team workspace's results folder; any other workspace's own folder.
// spec: ordin-desktop/components/AuthoringService#AB-12c
pub struct DesktopResultsFolders {
    folders: Mutex<HashMap<WorkspaceId, PathBuf>>,
}

impl DesktopResultsFolders {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            folders: Mutex::new(HashMap::new()),
        })
    }

    /// Reads one workspace's folder; a failure leaves the folder unknown (the service then refuses
    /// the save with its own code).
    pub async fn refresh(
        &self,
        workspaces: &WorkspaceService,
        files: &FileService,
        ws: WorkspaceId,
    ) {
        let Ok(workspace) = workspaces.get(ws).await else {
            return;
        };
        let place = match workspaces.results_folder(ws).await {
            Ok(Some(results)) => results,
            _ => workspace.own_folder_place_id,
        };
        if let Ok(place) = files.place(place).await {
            lock(&self.folders).insert(ws, PathBuf::from(place.path));
        }
    }

    /// Every active workspace now, then each workspace as it is opened, until the Workspace Service
    /// goes.
    pub fn follow(self: &Arc<Self>, workspaces: Arc<WorkspaceService>, files: Arc<FileService>) {
        let me = self.clone();
        let mut opened = workspaces.opened();
        tokio::spawn(async move {
            if let Ok(active) = workspaces.list(WorkspaceListFilter::Active).await {
                for workspace in active {
                    me.refresh(&workspaces, &files, workspace.id).await;
                }
            }
            loop {
                match opened.recv().await {
                    Ok(ws) => me.refresh(&workspaces, &files, ws).await,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }
}

impl ResultsFolders for DesktopResultsFolders {
    fn results_folder(&self, workspace: WorkspaceId) -> Option<PathBuf> {
        lock(&self.folders).get(&workspace).cloned()
    }
}

/// `ReviewerRuns` over `OrdinHost::add_reviewer_run` (OH-DC-8). Any refusal is the reviewer not
/// starting, which the service turns into `ReviewerUnavailable` (AB-19).
pub struct DesktopReviewerRuns {
    pub host: Arc<OrdinHost>,
}

#[async_trait::async_trait]
impl ReviewerRuns for DesktopReviewerRuns {
    async fn add_reviewer_run(
        &self,
        workspace: WorkspaceId,
        brief: String,
    ) -> Result<RunId, AuthoringError> {
        self.host
            .add_reviewer_run(ReviewerRunRequest {
                workspace_id: workspace,
                brief,
            })
            .await
            .map_err(|e| {
                tracing::warn!(
                    component = "desktop",
                    code = e.code().as_str(),
                    "authoring.reviewer_not_started"
                );
                AuthoringError::StoreFailed
            })
    }
}

/// `PartChecks` over the Checker: each written part goes through `check_part` with the vocabulary the
/// round's own vocabulary parts declare; a failure-severity finding fails the part on that check.
// spec: ordin-desktop/components/AuthoringService#AB-16a
pub struct DesktopPartChecks {
    pub checker: Arc<Checker>,
}

#[async_trait::async_trait]
impl PartChecks for DesktopPartChecks {
    async fn check(
        &self,
        _folder: &Path,
        parts: &[ModelPart],
    ) -> Result<Vec<CheckFailure>, AuthoringError> {
        let vocabularies: Vec<&ModelPart> = parts
            .iter()
            .filter(|p| p.kind == PartKind::Vocabulary)
            .collect();
        let vocabulary = VocabularySet::from_parts(&vocabularies).unwrap_or_default();
        let mut failing = Vec::new();
        for part in parts {
            for finding in self.checker.check_part(part, &vocabulary) {
                if finding.severity == Severity::Failure {
                    failing.push(CheckFailure {
                        part: finding
                            .part_identifier
                            .unwrap_or_else(|| part.manifest.metadata.id.clone()),
                        check: finding.code,
                    });
                }
            }
        }
        Ok(failing)
    }
}

/// Marks every installed agent builder as the builder's instance with the tool provider: now, and
/// again each time a workspace is opened.
// Each workspace has its own agent builder instance; the installed agents are read by their
// identifier at start and whenever a workspace is opened.
// spec: ordin-desktop/components/AuthoringService#AB-19a
// spec: ordin-desktop/components/AuthoringService#AB-23a
pub fn follow_builders(
    provider: Arc<AuthoringToolProvider>,
    packages: Arc<PackageCatalogue>,
    workspaces: Arc<WorkspaceService>,
) {
    let mut opened = workspaces.opened();
    tokio::spawn(async move {
        register_builders(&provider, &packages).await;
        loop {
            match opened.recv().await {
                Ok(_) => register_builders(&provider, &packages).await,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    });
}

async fn register_builders(provider: &AuthoringToolProvider, packages: &PackageCatalogue) {
    match packages.list(None).await {
        Ok(agents) => agents
            .iter()
            .filter(|a| a.agent_identifier == AGENT_BUILDER_IDENTIFIER)
            .for_each(|a| provider.register_builder_instance(a.instance.id)),
        Err(error) => tracing::warn!(
            component = "desktop",
            code = error.code,
            "authoring.builders_not_read"
        ),
    }
}
