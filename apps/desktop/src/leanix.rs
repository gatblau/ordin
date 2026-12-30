//! LeanIX in the desktop program (OrdinDesktop.md DSK-LX-1): the row that builds the LeanIX Adapter
//! and starts the LeanIX Service, compiled only with the `leanix` switch.
//!
//! The sign-in window is the shell's (DSK-LX-2), handed over in `CoreInputs.leanix_window`. A core
//! started without one (the tests, or a build whose shell has no window yet) gets [`NoSignInWindow`],
//! which opens nothing and answers that the window could not be opened, so `leanix.connect` fails
//! with `LEANIX_WINDOW_UNAVAILABLE` and no pass is ever read.

use std::sync::Arc;
use std::time::Duration;

use ordin_approval::ApprovalService;
use ordin_identity::IdentityService;
use ordin_journal::Journal;
use ordin_leanix::{CapturedPasses, LeanixAdapter, LeanixAdapterDeps, SignInWindow, WindowError};
use ordin_leanix_service::{AgentNames, LeanixService, LeanixServiceDeps, LeanixServiceError};
use ordin_mcp_front::{McpFront, ProgramProfile, ToolRegistry};
use ordin_package_inspector::PackageInspector;
use ordin_types::{AgentInstanceId, WorkspaceId};

/// LXS-AN-1: an agent's display name from the Package Inspector's directory of the workspace. A
/// failed lookup answers `None`, so the card says "Drafted by an agent".
// spec: ordin-desktop/components/LeanixService#LXS-AN-1
pub struct DirectoryNames(pub Arc<PackageInspector>);

#[async_trait::async_trait]
impl AgentNames for DirectoryNames {
    async fn display_name(
        &self,
        workspace_id: WorkspaceId,
        agent: AgentInstanceId,
    ) -> Option<String> {
        let entries = self.0.directory(workspace_id).await.ok()?;
        entries
            .into_iter()
            .find(|e| e.agent_instance_id == agent)
            .map(|e| e.display_name)
    }
}

/// The window of a core with no shell window: every call answers `Unavailable`.
pub struct NoSignInWindow;

#[async_trait::async_trait]
impl SignInWindow for NoSignInWindow {
    async fn sign_in(
        &self,
        _page_url: &reqwest::Url,
        _timeout: Duration,
    ) -> Result<CapturedPasses, WindowError> {
        Err(WindowError::Unavailable)
    }

    async fn read_stored(
        &self,
        _page_url: &reqwest::Url,
        _timeout: Duration,
    ) -> Result<CapturedPasses, WindowError> {
        Err(WindowError::Unavailable)
    }

    async fn store_passes(
        &self,
        _page_url: &reqwest::Url,
        _passes: &CapturedPasses,
    ) -> Result<(), WindowError> {
        Err(WindowError::Unavailable)
    }

    async fn clear_storage(&self) -> Result<(), WindowError> {
        Err(WindowError::Unavailable)
    }
}

/// What the LeanIX row needs from the rows before it.
pub struct LeanixRowDeps {
    pub identity: Arc<IdentityService>,
    pub approvals: Arc<ApprovalService>,
    pub journal: Journal,
    pub mcp_front: Arc<McpFront>,
    pub inspector: Arc<PackageInspector>,
    pub window: Option<Arc<dyn SignInWindow>>,
    pub http: reqwest::Client,
}

/// DSK-LX-1 step 1 (as amended by DSK-LX-2): the adapter over Identity, the shell's window (or
/// [`NoSignInWindow`]) and the shared client.
// spec: ordin-desktop/components/OrdinDesktop#DSK-LX-1
pub fn adapter(
    identity: Arc<IdentityService>,
    window: Option<Arc<dyn SignInWindow>>,
    http: reqwest::Client,
) -> LeanixAdapter {
    LeanixAdapter::new(LeanixAdapterDeps {
        identity,
        window: window.unwrap_or_else(|| Arc::new(NoSignInWindow)),
        http,
    })
}

/// DSK-LX-1 step 3: the service, started after the Approval Service (whose row comes earlier),
/// with the MCP Front as its registry. The provider is registered by the step after the row.
// spec: ordin-desktop/components/OrdinDesktop#DSK-LX-1
pub async fn start_service(
    adapter: Arc<LeanixAdapter>,
    approvals: Arc<ApprovalService>,
    journal: Journal,
    registry: Arc<dyn ToolRegistry>,
    agent_names: Arc<dyn AgentNames>,
) -> Result<Arc<LeanixService>, LeanixServiceError> {
    LeanixService::start(LeanixServiceDeps {
        adapter,
        approvals,
        journal,
        registry,
        program: ProgramProfile::Desktop,
        agent_names,
    })
    .await
}

/// Row 3.30b: [`adapter`], then [`start_service`]. The import into the register uses the same adapter.
pub async fn start(
    deps: LeanixRowDeps,
) -> Result<(Arc<LeanixAdapter>, Arc<LeanixService>), LeanixServiceError> {
    let adapter = Arc::new(adapter(deps.identity, deps.window, deps.http));
    let service = start_service(
        Arc::clone(&adapter),
        deps.approvals,
        deps.journal,
        deps.mcp_front as Arc<dyn ToolRegistry>,
        Arc::new(DirectoryNames(deps.inspector)),
    )
    .await?;
    Ok((adapter, service))
}
