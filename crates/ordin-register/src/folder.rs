//! What the register asks of the folder of a repository (RegisterService.md RGS-GS-1 to RGS-GS-17). The
//! program answers it with the Team Knowledge Service and the Push Service, so this crate knows of neither
//! (OrdinDesktop.md DSK-RG-15).

use ordin_types::domain::register::{FolderPlace, SharedAccess};
use ordin_types::time::Timestamp;
use ordin_types::{ApprovalId, ExternalActionKey};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::RegisterError;
use crate::model::RegisterSummary;

/// The end of a place's branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTip {
    /// `None`: the repository is empty.
    pub commit: Option<String>,
    /// `None`: there is no such folder.
    pub tree: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderFile {
    /// Below the place's folder.
    pub path: String,
    /// Git's own hash of the file.
    pub file_id: String,
    pub size: u64,
    /// False for a link or a submodule.
    pub regular: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCommit {
    pub commit: String,
    pub tree: String,
    /// Path and file id of each file written.
    pub file_ids: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderVersion {
    /// `None`: deleted.
    pub file_id: Option<String>,
    pub author: String,
    pub at: Timestamp,
}

/// Who allowed a push.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PushAsked {
    Person,
    Approval(ApprovalId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedFolderError {
    Address,
    SignIn,
    NoAccess,
    ReadOnly,
    Unreachable,
    /// The branch has a commit that the push is not based on.
    Moved,
    Refused,
    /// Whether the push arrived is not known.
    Unknown,
    /// The copy on this computer cannot be read or written.
    Local,
}

impl From<SharedFolderError> for RegisterError {
    fn from(error: SharedFolderError) -> Self {
        match error {
            SharedFolderError::Address => RegisterError::SharedAddress,
            SharedFolderError::SignIn => RegisterError::SharedSignIn,
            SharedFolderError::NoAccess => RegisterError::SharedNoAccess,
            SharedFolderError::ReadOnly => RegisterError::SharedReadOnly,
            SharedFolderError::Unreachable => RegisterError::SharedUnreachable,
            SharedFolderError::Moved => RegisterError::SharedBusy,
            SharedFolderError::Refused => RegisterError::SharedRefused,
            SharedFolderError::Unknown => RegisterError::SharedUnknown,
            SharedFolderError::Local => RegisterError::Store,
        }
    }
}

/// Folders of repositories, one copy of each repository on this computer.
#[async_trait::async_trait]
pub trait SharedFolders: Send + Sync {
    /// The place an address means; it asks nothing about what is there.
    async fn place(&self, address: &str) -> Result<FolderPlace, SharedFolderError>;
    async fn access(&self, place: &FolderPlace) -> Result<SharedAccess, SharedFolderError>;
    async fn fetch(&self, place: &FolderPlace) -> Result<FolderTip, SharedFolderError>;
    /// Every file of the folder at a commit of the copy.
    async fn list(
        &self,
        place: &FolderPlace,
        commit: &str,
    ) -> Result<Vec<FolderFile>, SharedFolderError>;
    /// The bytes of each file, in the order asked.
    async fn read(
        &self,
        place: &FolderPlace,
        file_ids: &[String],
        max_bytes: u64,
    ) -> Result<Vec<Vec<u8>>, SharedFolderError>;
    /// One commit on `parent` in the copy; `None` deletes a file.
    async fn commit(
        &self,
        place: &FolderPlace,
        parent: Option<&str>,
        changes: Vec<(String, Option<Vec<u8>>)>,
        message: &str,
    ) -> Result<NewCommit, SharedFolderError>;
    /// Sends a commit to the branch, never forced.
    async fn push(
        &self,
        place: &FolderPlace,
        commit: &str,
        key: ExternalActionKey,
        asked: PushAsked,
    ) -> Result<(), SharedFolderError>;
    /// Closes the external action of a push whose outcome was found out later.
    async fn settle(&self, key: ExternalActionKey, arrived: bool) -> Result<(), SharedFolderError>;
    /// True when the branch, as last fetched, has the commit.
    async fn contains(&self, place: &FolderPlace, commit: &str) -> Result<bool, SharedFolderError>;
    /// The last versions of a file, newest first.
    async fn history(
        &self,
        place: &FolderPlace,
        path: &str,
        limit: u32,
    ) -> Result<Vec<FolderVersion>, SharedFolderError>;
    /// The places that registers use now; the copies of others may go.
    async fn in_use(&self, places: Vec<FolderPlace>);
}

/// What is at an address, before anything is connected.
// spec: ordin-desktop/components/RegisterService#RGS-GS-4
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FolderLook {
    pub place: FolderPlace,
    pub label: String,
    pub access: SharedAccess,
    /// The register that is there.
    pub holds: Option<FolderHolds>,
    /// The register of this computer that has the place.
    pub used_by: Option<RegisterSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FolderHolds {
    pub shared_id: Uuid,
    pub name: String,
    pub items: u32,
}

/// "acme/architecture › architecture-register".
pub(crate) fn label(repository: &str, folder: &str) -> String {
    format!("{repository} › {folder}")
}
