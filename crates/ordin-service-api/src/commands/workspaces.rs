//! Workspaces — restated from `WorkspaceService.md` (SA-RECON-02).
//!
//! Workspaces, their links, grants, Confluence links, email links and chat grants. The entities are 2C
//! types and are imported; the service's own inputs and results are restated here. `workspaces.tree`
//! takes and returns this spec's root types (`WorkspaceRef`, `WorkspaceTree`).

use ordin_types::prelude::*;
use serde::{Deserialize, Serialize};

use super::confluence::ConfluenceLocation;
use super::rules;
use super::sharepoint::SharePointLocation;
use crate::api::{CommandInput, InputRejection};

pub use ordin_types::domain::{
    ConfluenceLink, EmailAccess, EmailGrant, EmailLink, EmailLinkKind, FolderAccess, FolderGrant,
    Grantee, SlackAccess, SlackGrant, SourceLink, TelegramAccess, TelegramGrant, WorkingCopyItem,
    Workspace,
};

/// `Workspace.name`: 1–80 characters after trimming (2C, LD-24).
const WORKSPACE_NAME_MAX_CHARS: usize = 80;
/// `SourceLink.display_name`: 1–120 characters.
const LINK_NAME_MAX_CHARS: usize = 120;
/// `SourceLink.origin_location`: 1–2,048 bytes.
const ORIGIN_LOCATION_MAX_BYTES: usize = 2048;
/// A local path: at most 4,096 bytes (2C shared path rule).
const LOCAL_PATH_MAX_BYTES: usize = 4096;
/// `LinkLocation::GitRemote.branch`: 1–255 characters.
const BRANCH_MAX_CHARS: usize = 255;
/// `LinkLocation::GitRemote.path`: at most 1,024 bytes.
const GIT_PATH_MAX_BYTES: usize = 1024;
/// `EmailLink.folder_or_label`: 1–255 characters.
const FOLDER_OR_LABEL_MAX_CHARS: usize = 255;
/// `EmailLink.addresses`: at most 200, each at most 254 characters.
const MAX_ADDRESSES: usize = 200;
const ADDRESS_MAX_CHARS: usize = 254;
/// `EmailLink.domains`: at most 100.
const MAX_DOMAINS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceListFilter {
    Active,
    Archived,
    InBin,
    NotInBin,
}

/// Where a new link points.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LinkLocation {
    LocalFolder {
        path: String,
    },
    GitRepositoryFolder {
        path: String,
    },
    Sharepoint {
        location: SharePointLocation,
    },
    Confluence {
        location: ConfluenceLocation,
    },
    /// A folder of a GitHub or GitLab repository, linked without a local clone (SA-CLOSE-03). `url`
    /// `https://<host>/<owner>/<name>(.git)?` or `git@<host>:<owner>/<name>(.git)?`; `branch` 1–255
    /// characters; `path` relative to the repository root, "" for the root, ≤ 1,024 bytes, no `..`.
    GitRemote {
        url: String,
        branch: String,
        path: String,
    },
    /// A Jira Cloud issue address as the person pasted or picked it (amended January 2026, ADR-106).
    JiraIssue {
        address: String,
    },
}

/// How far the first read of a remote link has got.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct LinkProgress {
    pub source_link_id: SourceLinkId,
    pub listed: u64,
    pub read: u64,
    /// Beyond `LINK_READ_BUDGET` or failed.
    pub not_read: u64,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct OpenReport {
    pub workspace: Workspace,
    /// Changes found by the adapters at this open.
    pub origin_changes: u32,
    pub checks_failed: Vec<SourceLinkId>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct BinImpact {
    /// Documents changed here and not yet sent back (working-copy items not `read`/`pushed`, and held edits).
    pub unsent_changes: u32,
    /// Display names, at most 10.
    pub documents: Vec<String>,
}

// ---- inputs ----

/// Declares the inputs whose only field is one identifier and that carry no rule beyond its type.
macro_rules! id_inputs {
    ($($(#[$doc:meta])* $name:ident { $field:ident: $ty:ty });* $(;)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
        #[serde(rename_all = "snake_case", deny_unknown_fields)]
        pub struct $name {
            pub $field: $ty,
        }

        impl CommandInput for $name {
            fn check(&mut self) -> Result<(), InputRejection> {
                Ok(())
            }
        }
    )*};
}

id_inputs! {
    /// `workspaces.archive`.
    WorkspacesArchiveInput { workspace_id: WorkspaceId };
    /// `workspaces.restore`.
    WorkspacesRestoreInput { workspace_id: WorkspaceId };
    /// `workspaces.bin_impact`.
    WorkspacesBinImpactInput { workspace_id: WorkspaceId };
    /// `workspaces.move_to_bin`.
    WorkspacesMoveToBinInput { workspace_id: WorkspaceId };
    /// `workspaces.restore_from_bin`.
    WorkspacesRestoreFromBinInput { workspace_id: WorkspaceId };
    /// `workspaces.delete_from_bin`.
    WorkspacesDeleteFromBinInput { workspace_id: WorkspaceId };
    /// `workspaces.list`.
    WorkspacesListInput { filter: WorkspaceListFilter };
    /// `workspaces.open`.
    WorkspacesOpenInput { workspace_id: WorkspaceId };
    /// `workspaces.links`.
    WorkspacesLinksInput { workspace_id: WorkspaceId };
    /// `workspaces.code_settings` (SVC-CG-3, 2C W-CG-8).
    WorkspacesCodeSettingsInput { workspace_id: WorkspaceId };
    /// `workspaces.confirm_link`.
    WorkspacesConfirmLinkInput { source_link_id: SourceLinkId };
    /// `workspaces.decline_link`.
    WorkspacesDeclineLinkInput { source_link_id: SourceLinkId };
    /// `workspaces.remove_link`.
    WorkspacesRemoveLinkInput { source_link_id: SourceLinkId };
    /// `workspaces.link_progress`.
    WorkspacesLinkProgressInput { source_link_id: SourceLinkId };
    /// `workspaces.grants`.
    WorkspacesGrantsInput { workspace_id: WorkspaceId };
    /// `workspaces.pause_confluence_link`.
    WorkspacesPauseConfluenceLinkInput { confluence_link_id: ConfluenceLinkId };
    /// `workspaces.resume_confluence_link`.
    WorkspacesResumeConfluenceLinkInput { confluence_link_id: ConfluenceLinkId };
    /// `workspaces.remove_confluence_link`.
    WorkspacesRemoveConfluenceLinkInput { confluence_link_id: ConfluenceLinkId };
    /// `workspaces.working_copy_items` (SVC-SCR-5).
    WorkspacesWorkingCopyItemsInput { source_link_id: SourceLinkId };
    /// `workspaces.confluence_links` (SVC-CL-1): a workspace's publishing links, in the order made.
    WorkspacesConfluenceLinksInput { workspace_id: WorkspaceId };
    /// `workspaces.confluence_publishing` (SVC-AUTO-1).
    WorkspacesConfluencePublishingInput { confluence_link_id: ConfluenceLinkId };
    /// `workspaces.email_links`.
    WorkspacesEmailLinksInput { workspace_id: WorkspaceId };
    /// `workspaces.remove_email_link`.
    WorkspacesRemoveEmailLinkInput { email_link_id: EmailLinkId };
    /// `workspaces.telegram_grants`.
    WorkspacesTelegramGrantsInput { workspace_id: WorkspaceId };
    /// `workspaces.slack_grants`.
    WorkspacesSlackGrantsInput { workspace_id: WorkspaceId };
}

/// Whether the person's own changes in a linked folder are pushed to Confluence without a card
/// (`AutomaticPublishing`, ConfluenceAdapter.md, restated).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AutomaticPublishing {
    On,
    Off,
}

/// `workspaces.confluence_publishing`: a linked folder's automatic publishing, restated field for
/// field from `WorkspaceService.md` (`ConfluencePublishing`, SA-WS-AUTO-03).
// spec: ordin-desktop/components/ServiceApi#SVC-AUTO-1
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct ConfluencePublishing {
    pub confluence_link_id: ConfluenceLinkId,
    pub automatic: AutomaticPublishing,
    /// The grantees whose grants turn automatic publishing off, in the order of their grants'
    /// `granted_at`, without repeats; empty when `automatic` is `on`.
    pub turned_off_by: Vec<Grantee>,
}

/// The longest `origin_path` of `workspaces.read_item`, in bytes (SVC-SCR-5).
const ORIGIN_PATH_MAX_BYTES: usize = 1024;

/// `workspaces.read_item` (SVC-SCR-5): reads an item left unread, or brings a Jira item up to date.
// spec: ordin-desktop/components/ServiceApi#SVC-SCR-5
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesReadItemInput {
    pub source_link_id: SourceLinkId,
    pub origin_path: String,
}

impl CommandInput for WorkspacesReadItemInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.origin_path, 1, ORIGIN_PATH_MAX_BYTES, "/origin_path")?;
        if self.origin_path.chars().any(char::is_control) {
            return Err(rules::reject("/origin_path"));
        }
        Ok(())
    }
}

/// `workspaces.working_copy_item_at`: the working-copy item at a place's path, if any.
// spec: ordin-desktop/components/ServiceApi#SVC-SB-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesWorkingCopyItemAtInput {
    pub place_id: PlaceId,
    pub path: String,
}

impl CommandInput for WorkspacesWorkingCopyItemAtInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.path, 1, ORIGIN_PATH_MAX_BYTES, "/path")?;
        if self.path.chars().any(char::is_control) {
            return Err(rules::reject("/path"));
        }
        Ok(())
    }
}

/// `workspaces.create`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesCreateInput {
    pub name: String,
}

/// `workspaces.rename`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesRenameInput {
    pub workspace_id: WorkspaceId,
    pub name: String,
}

/// `workspaces.empty_bin`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesEmptyBinInput {}

/// `workspaces.empty_bin`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct WorkspacesEmptyBinResult {
    pub deleted: u32,
}

/// `workspaces.add_link`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesAddLinkInput {
    pub workspace_id: WorkspaceId,
    pub location: LinkLocation,
    pub display_name: Option<String>,
    /// The filing path to file the new link in; absent, `null` or `""` is the top (SVC-LF-4).
    // spec: ordin-desktop/phase-2c-shared-types-wire#W-LF-2
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
}

/// `workspaces.file_link` (ServiceApi.md SVC-LF-1): files one link in a folder of the workspace's
/// own folder; `folder` is a filing path, `""` for the top.
// spec: ordin-desktop/components/ServiceApi#SVC-LF-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-LF-2
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesFileLinkInput {
    pub source_link_id: SourceLinkId,
    pub folder: String,
}

/// A group of the Documents tree (2C W-GR-1): `path` a group path without a trailing `/`;
/// `has_folder` whether its folder is on disk in the workspace's own folder.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct GroupEntry {
    pub path: String,
    pub name: String,
    pub has_folder: bool,
}

/// What `workspaces.restore_group` needs to bring a binned group back (2C W-GR-2);
/// `folder_ticket` is absent when the group had no folder on disk.
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-2
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct GroupBinTicket {
    pub workspace_id: WorkspaceId,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_ticket: Option<super::files::FolderBinTicket>,
}

/// `workspaces.create_group` (ServiceApi.md SVC-GR-1): `parent` "" is the top.
// spec: ordin-desktop/components/ServiceApi#SVC-GR-1
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesCreateGroupInput {
    pub workspace_id: WorkspaceId,
    pub parent: String,
    pub name: String,
}

/// `workspaces.groups` (ServiceApi.md SVC-GR-2): the groups directly under `parent`.
// spec: ordin-desktop/components/ServiceApi#SVC-GR-2
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesGroupsInput {
    pub workspace_id: WorkspaceId,
    pub parent: String,
}

/// `workspaces.rename_group` (ServiceApi.md SVC-GR-3).
// spec: ordin-desktop/components/ServiceApi#SVC-GR-3
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesRenameGroupInput {
    pub workspace_id: WorkspaceId,
    pub path: String,
    pub new_name: String,
}

/// `workspaces.bin_group` (ServiceApi.md SVC-GR-4).
// spec: ordin-desktop/components/ServiceApi#SVC-GR-4
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesBinGroupInput {
    pub workspace_id: WorkspaceId,
    pub path: String,
}

/// `workspaces.restore_group` (ServiceApi.md SVC-GR-5).
// spec: ordin-desktop/components/ServiceApi#SVC-GR-5
// spec: ordin-desktop/phase-2c-shared-types-wire#W-GR-3
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesRestoreGroupInput {
    pub ticket: GroupBinTicket,
}

/// `workspaces.set_grant`; `access` absent is "can't use": the grant is removed.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetGrantInput {
    pub workspace_id: WorkspaceId,
    pub grantee: Grantee,
    pub place_id: PlaceId,
    pub access: Option<FolderAccess>,
}

/// `workspaces.propose_confluence_link`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesProposeConfluenceLinkInput {
    pub workspace_id: WorkspaceId,
    pub place_id: PlaceId,
    pub folder: String,
    pub location: ConfluenceLocation,
}

/// `workspaces.add_email_link`: proposed, then confirmed.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesAddEmailLinkInput {
    pub workspace_id: WorkspaceId,
    pub kind: EmailLinkKind,
    pub folder_or_label: Option<String>,
    pub addresses: Vec<String>,
    pub domains: Vec<String>,
    pub display_name: String,
}

/// `workspaces.set_email_grant`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetEmailGrantInput {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: Option<EmailAccess>,
}

/// `workspaces.set_telegram_grant`.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetTelegramGrantInput {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: Option<TelegramAccess>,
}

/// `workspaces.set_slack_grant` (ADR-102).
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetSlackGrantInput {
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: Option<SlackAccess>,
}

/// `Workspace.name`: 1–80 characters after trimming.
fn workspace_name(name: &str) -> Result<(), InputRejection> {
    rules::text(name.trim(), 1, WORKSPACE_NAME_MAX_CHARS, "/name")
}

impl CommandInput for WorkspacesCreateInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        workspace_name(&self.name)
    }
}

impl CommandInput for WorkspacesRenameInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        workspace_name(&self.name)
    }
}

impl CommandInput for WorkspacesEmptyBinInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// True for `https://<host>/<owner>/<name>(.git)?` or `git@<host>:<owner>/<name>(.git)?`.
fn is_git_remote_url(url: &str) -> bool {
    let (host, rest) = if let Some(rest) = url.strip_prefix("https://") {
        match rest.split_once('/') {
            Some(parts) => parts,
            None => return false,
        }
    } else if let Some(rest) = url.strip_prefix("git@") {
        match rest.split_once(':') {
            Some(parts) => parts,
            None => return false,
        }
    } else {
        return false;
    };
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut segments = rest.split('/');
    let segment_ok = |s: Option<&str>| {
        s.is_some_and(|s| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
    };
    rules::is_host(host)
        && segment_ok(segments.next())
        && segment_ok(segments.next())
        && segments.next().is_none()
}

/// The forms of a link location's fields (WorkspaceService.md `LinkLocation`, 2C `SourceLink`).
fn check_location(location: &LinkLocation) -> Result<(), InputRejection> {
    match location {
        LinkLocation::LocalFolder { path } | LinkLocation::GitRepositoryFolder { path } => {
            rules::bytes(path, 1, LOCAL_PATH_MAX_BYTES, "/location/path")
        }
        // The adapters' location types carry their own forms, checked by the adapter.
        LinkLocation::Sharepoint { .. } | LinkLocation::Confluence { .. } => Ok(()),
        LinkLocation::GitRemote { url, branch, path } => {
            if !is_git_remote_url(url) {
                return Err(rules::reject("/location/url"));
            }
            rules::text(branch, 1, BRANCH_MAX_CHARS, "/location/branch")?;
            if !path.is_empty() {
                rules::relative_path(path, "/location/path")?;
            }
            rules::bytes(path, 0, GIT_PATH_MAX_BYTES, "/location/path")
        }
        // The canonical issue form is the Jira Adapter's (`WS_JIRA_ADDRESS_INVALID`); only the
        // stored origin location's length is checked here.
        LinkLocation::JiraIssue { address } => {
            rules::bytes(address, 1, ORIGIN_LOCATION_MAX_BYTES, "/location/address")
        }
    }
}

impl CommandInput for WorkspacesAddLinkInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        check_location(&self.location)?;
        rules::opt_text(&self.display_name, 1, LINK_NAME_MAX_CHARS, "/display_name")?;
        match &self.folder {
            Some(folder) => rules::bytes(folder, 0, FILING_PATH_MAX_BYTES, "/folder"),
            None => Ok(()),
        }
    }
}

/// A filing path is at most 2 048 bytes (WorkspaceService.md *Filing path*); its form and folder are
/// the Workspace Service's check (`WS_LINK_FOLDER_NOT_FOUND`).
const FILING_PATH_MAX_BYTES: usize = 2048;

// spec: ordin-desktop/components/ServiceApi#SVC-LF-1
impl CommandInput for WorkspacesFileLinkInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.folder, 0, FILING_PATH_MAX_BYTES, "/folder")
    }
}

/// A group's name is at most 1 024 bytes (SVC-GR-7); its form is the Workspace Service's check.
const GROUP_NAME_MAX_BYTES: usize = 1024;

// SVC-GR-7: group paths are bounded as `workspaces.file_link`'s `folder`, names at 1 024 bytes.
// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
impl CommandInput for WorkspacesCreateGroupInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.parent, 0, FILING_PATH_MAX_BYTES, "/parent")?;
        rules::bytes(&self.name, 0, GROUP_NAME_MAX_BYTES, "/name")
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
impl CommandInput for WorkspacesGroupsInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.parent, 0, FILING_PATH_MAX_BYTES, "/parent")
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
impl CommandInput for WorkspacesRenameGroupInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.path, 0, FILING_PATH_MAX_BYTES, "/path")?;
        rules::bytes(&self.new_name, 0, GROUP_NAME_MAX_BYTES, "/new_name")
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
impl CommandInput for WorkspacesBinGroupInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.path, 0, FILING_PATH_MAX_BYTES, "/path")
    }
}

// spec: ordin-desktop/components/ServiceApi#SVC-GR-7
impl CommandInput for WorkspacesRestoreGroupInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        rules::bytes(&self.ticket.path, 0, FILING_PATH_MAX_BYTES, "/ticket/path")
    }
}

impl CommandInput for WorkspacesSetGrantInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

impl CommandInput for WorkspacesProposeConfluenceLinkInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

impl CommandInput for WorkspacesAddEmailLinkInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        // 2C `EmailLink`: a folder or label alone, or at least one address or domain and no folder.
        match self.kind {
            EmailLinkKind::FolderOrLabel => {
                let Some(folder) = &self.folder_or_label else {
                    return Err(rules::reject("/folder_or_label"));
                };
                rules::text(folder, 1, FOLDER_OR_LABEL_MAX_CHARS, "/folder_or_label")?;
                rules::count(&self.addresses, 0, 0, "/addresses")?;
                rules::count(&self.domains, 0, 0, "/domains")?;
            }
            EmailLinkKind::PeopleAndDomains => {
                if self.folder_or_label.is_some() {
                    return Err(rules::reject("/folder_or_label"));
                }
                if self.addresses.is_empty() && self.domains.is_empty() {
                    return Err(rules::reject("/addresses"));
                }
            }
        }
        rules::count(&self.addresses, 0, MAX_ADDRESSES, "/addresses")?;
        for (i, address) in self.addresses.iter().enumerate() {
            rules::email(address, 3, ADDRESS_MAX_CHARS, &format!("/addresses/{i}"))?;
        }
        rules::count(&self.domains, 0, MAX_DOMAINS, "/domains")?;
        for (i, domain) in self.domains.iter().enumerate() {
            rules::host(domain, &format!("/domains/{i}"))?;
        }
        Ok(())
    }
}

impl CommandInput for WorkspacesSetEmailGrantInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

impl CommandInput for WorkspacesSetTelegramGrantInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

impl CommandInput for WorkspacesSetSlackGrantInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// One linked repository's "Workflows may commit to their own branch" switch (2C W-CG-6).
// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-6
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct RepositoryCodeSetting {
    pub workspace_id: WorkspaceId,
    pub place_id: PlaceId,
    pub workflows_may_commit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<Timestamp>,
}

/// `workspaces.set_workflow_commit` (SVC-CG-3, 2C W-CG-8): `on = true` is sent only with `confirmed`.
// spec: ordin-desktop/components/ServiceApi#SVC-CG-3
// spec: ordin-desktop/phase-2c-shared-types-wire#W-CG-8
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetWorkflowCommitInput {
    pub workspace_id: WorkspaceId,
    pub place_id: PlaceId,
    pub on: bool,
    pub confirmed: bool,
}

impl CommandInput for WorkspacesSetWorkflowCommitInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// A workspace's principles, boundaries and autonomy switch (W-AU-4, SVC-AU-1).
// spec: ordin-desktop/phase-2c-shared-types-wire#W-AU-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct WorkspacePrinciplesView {
    pub workspace_id: WorkspaceId,
    pub principles: Vec<String>,
    pub boundaries: Vec<String>,
    pub autonomy_on: bool,
}

/// `workspaces.principles` (SVC-AU-1).
// spec: ordin-desktop/components/ServiceApi#SVC-AU-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesPrinciplesInput {
    pub workspace_id: WorkspaceId,
}

impl CommandInput for WorkspacesPrinciplesInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// At most 20 principles and 20 boundaries, each 1–300 characters after trimming (SVC-AU-1).
const PRINCIPLES_MAX: usize = 20;
const PRINCIPLE_MAX_CHARS: usize = 300;

/// `SVC_INPUT_INVALID` at `/<field>` for a list over 20, at `/<field>/<i>` for a text empty after
/// trimming or over 300 characters; otherwise the texts trimmed.
// spec: ordin-desktop/components/ServiceApi#SVC-AU-1
fn check_principle_list(list: &mut [String], field: &str) -> Result<(), InputRejection> {
    if list.len() > PRINCIPLES_MAX {
        return Err(rules::reject(&format!("/{field}")));
    }
    for (i, text) in list.iter_mut().enumerate() {
        let trimmed = text.trim();
        let chars = trimmed.chars().count();
        if chars == 0 || chars > PRINCIPLE_MAX_CHARS {
            return Err(rules::reject(&format!("/{field}/{i}")));
        }
        *text = trimmed.to_owned();
    }
    Ok(())
}

/// `workspaces.set_principles` (SVC-AU-1).
// spec: ordin-desktop/components/ServiceApi#SVC-AU-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetPrinciplesInput {
    pub workspace_id: WorkspaceId,
    pub principles: Vec<String>,
    pub boundaries: Vec<String>,
}

impl CommandInput for WorkspacesSetPrinciplesInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        check_principle_list(&mut self.principles, "principles")?;
        check_principle_list(&mut self.boundaries, "boundaries")
    }
}

/// `workspaces.set_autonomy` (SVC-AU-1).
// spec: ordin-desktop/components/ServiceApi#SVC-AU-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetAutonomyInput {
    pub workspace_id: WorkspaceId,
    pub on: bool,
}

impl CommandInput for WorkspacesSetAutonomyInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// A function the person shows or hides for each workspace.
// spec: ordin-desktop/components/WorkspaceService#WS-FN-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceFunction {
    Agents,
    Architecture,
    Dashboards,
    Minutes,
    Email,
    Telegram,
    Slack,
    Knowledge,
}

/// One function of a workspace. While `in_use` it cannot be hidden.
// spec: ordin-desktop/components/ServiceApi#SVC-FN-1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub struct FunctionView {
    pub function: WorkspaceFunction,
    pub shown: bool,
    pub in_use: bool,
}

/// `workspaces.functions`.
// spec: ordin-desktop/components/ServiceApi#SVC-FN-1
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesFunctionsInput {
    pub workspace_id: WorkspaceId,
}

impl CommandInput for WorkspacesFunctionsInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

/// `workspaces.set_function`.
// spec: ordin-desktop/components/ServiceApi#SVC-FN-2
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub struct WorkspacesSetFunctionInput {
    pub workspace_id: WorkspaceId,
    pub function: WorkspaceFunction,
    pub on: bool,
}

impl CommandInput for WorkspacesSetFunctionInput {
    fn check(&mut self) -> Result<(), InputRejection> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused_at(result: Result<(), InputRejection>) -> String {
        let err = result.unwrap_err();
        assert_eq!(err.code, "SVC_INPUT_INVALID");
        err.at
    }

    #[test]
    fn workspace_names() {
        let mut ok = WorkspacesCreateInput {
            name: "  Q3 supplier review ".into(),
        };
        assert!(ok.check().is_ok());
        for bad in ["   ", &"x".repeat(81)] {
            let mut create = WorkspacesCreateInput { name: bad.into() };
            assert_eq!(refused_at(create.check()), "/input/name");
            let mut rename = WorkspacesRenameInput {
                workspace_id: WorkspaceId::new(),
                name: bad.into(),
            };
            assert_eq!(refused_at(rename.check()), "/input/name");
        }
    }

    #[test]
    fn git_remote_urls() {
        for good in [
            "https://github.com/acme/supplier-docs",
            "https://gitlab.example.com/acme/docs.git",
            "git@github.com:acme/supplier-docs.git",
        ] {
            assert!(is_git_remote_url(good), "{good}");
        }
        for bad in [
            "http://github.com/acme/docs",
            "https://github.com/acme",
            "https://github.com/acme/docs/extra",
            "git@github.com/acme/docs",
            "git@github.com:acme/..",
            "https://github.com",
            "ssh://github.com/acme/docs",
        ] {
            assert!(!is_git_remote_url(bad), "{bad}");
        }
    }

    #[test]
    fn link_locations() {
        let add = |location| WorkspacesAddLinkInput {
            workspace_id: WorkspaceId::new(),
            location,
            display_name: None,
            folder: None,
        };
        let remote = |url: &str, branch: &str, path: &str| LinkLocation::GitRemote {
            url: url.into(),
            branch: branch.into(),
            path: path.into(),
        };
        let url = "https://github.com/acme/docs";
        assert!(add(remote(url, "main", "")).check().is_ok());
        assert!(add(remote(url, "main", "knowledge/team")).check().is_ok());
        let cases = [
            (remote("x", "main", ""), "/input/location/url"),
            (remote(url, "", ""), "/input/location/branch"),
            (remote(url, "main", "../x"), "/input/location/path"),
            (remote(url, "main", "/x"), "/input/location/path"),
            (
                LinkLocation::LocalFolder {
                    path: String::new(),
                },
                "/input/location/path",
            ),
            (
                LinkLocation::GitRepositoryFolder {
                    path: "x".repeat(4097),
                },
                "/input/location/path",
            ),
            (
                LinkLocation::JiraIssue {
                    address: String::new(),
                },
                "/input/location/address",
            ),
        ];
        for (location, at) in cases {
            assert_eq!(refused_at(add(location).check()), at);
        }
        assert!(add(LinkLocation::LocalFolder {
            path: "/Users/asha/Documents".into()
        })
        .check()
        .is_ok());
        assert!(add(LinkLocation::JiraIssue {
            address: "https://acme.atlassian.net/browse/ABC-12".into()
        })
        .check()
        .is_ok());
        let mut named = add(LinkLocation::LocalFolder { path: "/a".into() });
        named.display_name = Some(String::new());
        assert_eq!(refused_at(named.check()), "/input/display_name");
        let jira: LinkLocation = serde_json::from_value(
            serde_json::json!({"kind": "jira_issue", "address": "https://acme.atlassian.net/browse/ABC-12"}),
        )
        .unwrap();
        assert!(check_location(&jira).is_ok());
    }

    #[test]
    fn email_links() {
        let link = |kind, folder: Option<&str>, addresses: &[&str], domains: &[&str]| {
            WorkspacesAddEmailLinkInput {
                workspace_id: WorkspaceId::new(),
                kind,
                folder_or_label: folder.map(str::to_owned),
                addresses: addresses.iter().map(|s| s.to_string()).collect(),
                domains: domains.iter().map(|s| s.to_string()).collect(),
                display_name: "Kestrel".into(),
            }
        };
        use EmailLinkKind::{FolderOrLabel, PeopleAndDomains};
        assert!(link(FolderOrLabel, Some("Suppliers"), &[], &[])
            .check()
            .is_ok());
        assert!(link(
            PeopleAndDomains,
            None,
            &["sam@kestrel.example"],
            &["acme.example"]
        )
        .check()
        .is_ok());
        let many: Vec<String> = (0..201).map(|i| format!("p{i}@a.example")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let cases = [
            (
                link(FolderOrLabel, None, &[], &[]),
                "/input/folder_or_label",
            ),
            (
                link(FolderOrLabel, Some(""), &[], &[]),
                "/input/folder_or_label",
            ),
            (
                link(FolderOrLabel, Some("x"), &["a@b.c"], &[]),
                "/input/addresses",
            ),
            (
                link(FolderOrLabel, Some("x"), &[], &["a.example"]),
                "/input/domains",
            ),
            (
                link(PeopleAndDomains, Some("x"), &["a@b.c"], &[]),
                "/input/folder_or_label",
            ),
            (link(PeopleAndDomains, None, &[], &[]), "/input/addresses"),
            (
                link(PeopleAndDomains, None, &["nobody"], &[]),
                "/input/addresses/0",
            ),
            (
                link(PeopleAndDomains, None, &[], &["bad domain"]),
                "/input/domains/0",
            ),
            (link(PeopleAndDomains, None, &many, &[]), "/input/addresses"),
        ];
        for (mut input, at) in cases {
            assert_eq!(refused_at(input.check()), at);
        }
        let domains: Vec<String> = (0..101).map(|i| format!("d{i}.example")).collect();
        let domains: Vec<&str> = domains.iter().map(String::as_str).collect();
        assert_eq!(
            refused_at(link(PeopleAndDomains, None, &[], &domains).check()),
            "/input/domains"
        );
    }

    #[test]
    fn inputs_without_rules_pass() {
        let ws = WorkspaceId::new();
        let agent = AgentInstanceId::new();
        assert!(WorkspacesEmptyBinInput {}.check().is_ok());
        assert!(WorkspacesArchiveInput { workspace_id: ws }.check().is_ok());
        assert!(WorkspacesSetGrantInput {
            workspace_id: ws,
            grantee: Grantee::AgentInstance {
                agent_instance_id: agent
            },
            place_id: PlaceId::new(),
            access: None,
        }
        .check()
        .is_ok());
        assert!(WorkspacesSetEmailGrantInput {
            workspace_id: ws,
            agent_instance_id: agent,
            access: None
        }
        .check()
        .is_ok());
        assert!(WorkspacesSetTelegramGrantInput {
            workspace_id: ws,
            agent_instance_id: agent,
            access: None
        }
        .check()
        .is_ok());
        assert!(WorkspacesSetSlackGrantInput {
            workspace_id: ws,
            agent_instance_id: agent,
            access: None
        }
        .check()
        .is_ok());
        let refused = serde_json::from_value::<WorkspacesListInput>(
            serde_json::json!({"filter": "active", "extra": true}),
        );
        assert!(refused.is_err());
    }
}
