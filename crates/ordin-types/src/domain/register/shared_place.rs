//! A register shared through a folder of a repository: where it is, how current this computer's copy is,
//! and what a publish or a pull could not take (SharedTypes.md ST-RG-3).

use serde::{Deserialize, Deserializer, Serialize};

use crate::time::Timestamp;
use crate::RegisterItemId;

/// The folder of a repository that holds a register. What is read keeps the limits of each field.
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[derive(Debug, Clone, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct FolderPlace {
    /// 1–255 bytes, lower case.
    #[serde(deserialize_with = "host")]
    pub host: String,
    /// 1–255 bytes, "owner/name"; compared without regard to case.
    #[serde(deserialize_with = "repository")]
    pub repository: String,
    /// 1–255 bytes.
    #[serde(deserialize_with = "branch")]
    pub branch: String,
    /// 1–1,024 bytes, "/" between parts; no empty part, ".", ".." or control character.
    #[serde(deserialize_with = "folder")]
    pub folder: String,
}

/// The same place: the host and the repository without regard to case, as the table of places compares
/// them (DatabaseMigrations.md DM-RG-6).
impl PartialEq for FolderPlace {
    fn eq(&self, other: &Self) -> bool {
        self.host.eq_ignore_ascii_case(&other.host)
            && self.repository.eq_ignore_ascii_case(&other.repository)
            && self.branch == other.branch
            && self.folder == other.folder
    }
}

/// `raw` when it has 1 to `most` bytes and `fits`.
fn text<'de, D: Deserializer<'de>>(
    from: D,
    most: usize,
    expected: &str,
    fits: impl Fn(&str) -> bool,
) -> Result<String, D::Error> {
    let raw = String::deserialize(from)?;
    if (1..=most).contains(&raw.len()) && fits(&raw) {
        Ok(raw)
    } else {
        Err(serde::de::Error::custom(format!("expected {expected}")))
    }
}

/// Parts with "/" between them, none of which leaves the folder it is in.
fn is_path(raw: &str) -> bool {
    !raw.chars().any(char::is_control)
        && raw.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn host<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    text(from, 255, "a host in lower case", |raw| {
        !raw.chars().any(char::is_uppercase)
    })
}

fn repository<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    text(from, 255, "a repository as owner/name", |raw| {
        is_path(raw) && raw.contains('/')
    })
}

fn branch<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    text(from, 255, "a branch", |_| true)
}

fn folder<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    text(from, 1_024, "a folder inside the repository", is_path)
}

/// What the person may do in the repository.
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SharedAccess {
    ReadWrite,
    ReadOnly,
}

/// Where a register is shared, and how current this computer's copy of it is.
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct SharedPlace {
    pub place: FolderPlace,
    /// "acme/architecture › architecture-register".
    pub label: String,
    /// As last asked.
    pub access: SharedAccess,
    /// The last pull or publish that succeeded.
    pub as_of: Option<Timestamp>,
    /// Others published after `as_of`.
    pub newer: bool,
    pub left_out: u32,
    /// It is not yet known whether the last publish arrived.
    pub confirming: bool,
    /// The code of the last look or pull that failed.
    pub trouble: Option<String>,
    /// Ordin sends the changes made here and gets the others' by itself.
    // spec: ordin-desktop/components/RegisterService#RGS-GS-18
    #[serde(default)]
    pub in_step: bool,
    /// The changes it could not send, which wait for the person.
    #[serde(default)]
    pub held: u32,
}

/// A chosen item that a publish refused, and why.
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct PublishProblem {
    pub id: RegisterItemId,
    /// At most 200 characters.
    pub name: String,
    pub code: String,
}

/// A file of the shared folder that was not taken in, and why.
// spec: ordin-desktop/components/SharedTypes#ST-RG-3
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub struct LeftOutItem {
    /// At most 200 characters, cut in the middle.
    pub path: String,
    /// From the last good version.
    pub name: Option<String>,
    pub code: String,
}
