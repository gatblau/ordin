//! What travels to a team server (TeamCarrier.md, the team server carrier): the internal address of a
//! server-carried workspace, and each shared file as one team item. Received content is data: a path,
//! an id or a file that does not check is left out, never written.

use ordin_types::domain::register::TeamFunction;
use ordin_types::num::Sha256Hex;
use ordin_types::{BackendId, TeamId, TeamItemId, WorkspaceId};
use sha2::{Digest, Sha256};

use crate::carrier::SharedItemKind;
use crate::files::{self, ItemKind, PathKind};

/// The host of a server-carried workspace's address. No name of the public internet ends in it.
const HOST_SUFFIX: &str = ".team-server";
/// The branch of a server-carried workspace's address: a team server has none.
pub(crate) const BRANCH: &str = "main";
/// The marker a moved team folder holds at its root (Internal Logic 7).
// spec: ordin-desktop/components/TeamCarrier#moved.json
pub(crate) const MOVED_FILE: &str = "moved.json";
/// Text above this many bytes travels as a file, so a page of items stays small.
const INLINE_MAX_BYTES: usize = 256 * 1024;

/// Where a server-carried workspace lives.
///
/// The binding of a team folder names a host, a repository, a branch and a folder; a server-carried
/// workspace fills the same four with this address, so every rule written over them still holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServerAddress {
    pub backend: BackendId,
    pub team: TeamId,
    /// The workspace's key, the same on every member's desktop (TW-B).
    pub key: WorkspaceId,
}

impl ServerAddress {
    pub fn parse(host: &str, repository: &str) -> Option<ServerAddress> {
        let backend = BackendId::parse(host.strip_suffix(HOST_SUFFIX)?).ok()?;
        let (team, key) = repository.split_once('/')?;
        Some(ServerAddress {
            backend,
            team: TeamId::parse(team).ok()?,
            key: WorkspaceId::parse(key).ok()?,
        })
    }

    pub fn host(&self) -> String {
        format!("{}{HOST_SUFFIX}", self.backend)
    }

    pub fn repository(&self) -> String {
        format!("{}/{}", self.team, self.key)
    }

    pub fn url(&self) -> String {
        format!("https://{}/{}", self.host(), self.repository())
    }
}

/// An address on `host` with no team: enough to know who the person is on that server, which does not
/// depend on the team.
pub(crate) fn any_of(host: &str) -> Option<ServerAddress> {
    Some(ServerAddress {
        backend: BackendId::parse(host.strip_suffix(HOST_SUFFIX)?).ok()?,
        team: TeamId::new(),
        key: WorkspaceId::new(),
    })
}

pub(crate) fn is_server(host: &str) -> bool {
    host.ends_with(HOST_SUFFIX)
}

/// The item id of a path: the same on every desktop, so two people who change one file change one
/// item. It has the shape every id of the wire has (a version 7 UUID).
pub(crate) fn item_id(key: WorkspaceId, path: &str) -> TeamItemId {
    let digest = Sha256::digest(format!("ordin team item\n{key}\n{path}").as_bytes());
    let mut raw = [0u8; 16];
    raw.copy_from_slice(&digest[..16]);
    raw[6] = (raw[6] & 0x0f) | 0x70;
    raw[8] = (raw[8] & 0x3f) | 0x80;
    TeamItemId(uuid::Uuid::from_bytes(raw))
}

/// The kind and the function of a path; `None` for a name this build does not share.
///
// `SharedItemKind` names no kind for a fact's entities, sources, relationships and terms,
// nor for the folder's format file. The first four are what a fact refers to, so they travel with
// facts in the memory function: with memory off, nothing of memory leaves. The format file travels
// as a description.
// spec: ordin-desktop/components/TeamCarrier#TC-WR-3
// spec: ordin-desktop/components/TeamCarrier#SharedItemKind
pub(crate) fn kind_of(path: &str) -> Option<(SharedItemKind, TeamFunction)> {
    let kind = match files::classify(path)? {
        PathKind::Item {
            kind: ItemKind::Page,
            ..
        } => SharedItemKind::KnowledgePage,
        PathKind::Item { .. } => return Some((SharedItemKind::MemoryFact, TeamFunction::Memory)),
        PathKind::Format | PathKind::Description => SharedItemKind::Description,
        PathKind::Activity { .. } => SharedItemKind::ActivityEntry,
        PathKind::Result { .. } => SharedItemKind::Result,
        PathKind::Workflow { .. } => SharedItemKind::Workflow,
        PathKind::DocumentsFolder { .. } | PathKind::Document { .. } => SharedItemKind::Document,
        PathKind::Dashboard { .. } => SharedItemKind::Dashboard,
        PathKind::Minutes { .. } => SharedItemKind::Minutes,
        PathKind::Agent { .. } => SharedItemKind::Agent,
        // The address of a register goes through a repository only (TW-RG-3).
        PathKind::Register => return None,
    };
    Some((kind, TeamFunction::Workspace))
}

/// The wire's `item_kind`.
pub(crate) fn kind_text(kind: SharedItemKind) -> String {
    match serde_json::to_value(kind) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

/// A path that is safe to write below the workspace's root on every system.
pub(crate) fn path_ok(path: &str) -> bool {
    path.len() <= 1_024
        && path.split('/').all(|s| {
            !s.is_empty()
                && s != "."
                && s != ".."
                && !s.eq_ignore_ascii_case(".git")
                && !s.contains('\\')
                && !s.chars().any(char::is_control)
        })
}

/// A shared file as the wire carries it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Encoded {
    pub content: serde_json::Value,
    /// Set when the bytes travel as a file beside the item.
    pub file: Option<(Sha256Hex, u64)>,
}

/// The file's bytes read back from a memory item's JSON, exactly as this build writes them.
fn memory_bytes(path: &str, item: &serde_json::Value) -> Option<Vec<u8>> {
    let Some(PathKind::Item { kind, stem }) = files::classify(path) else {
        return None;
    };
    let raw = serde_json::to_vec(item).ok()?;
    Some(match kind {
        ItemKind::Fact => files::render_fact(&files::parse_fact(&raw, &stem).ok()?, ""),
        ItemKind::Entity => files::render(&files::parse_entity(&raw, &stem).ok()?),
        ItemKind::Source => files::render(&files::parse_source(&raw, &stem).ok()?),
        ItemKind::Relationship => files::render(&files::parse_relationship(&raw, &stem).ok()?),
        ItemKind::Term => files::render(&files::parse_term(&raw, &stem).ok()?),
        ItemKind::Page => return None,
    })
}

/// A memory item travels as its own JSON, so the team's search reads its words; it is used only when
/// the bytes come back exactly. Everything else travels as text, or as a file when it is large or
/// not text.
pub(crate) fn encode(path: &str, bytes: &[u8]) -> Encoded {
    if matches!(kind_of(path), Some((SharedItemKind::MemoryFact, _))) {
        if let Ok(item) = serde_json::from_slice::<serde_json::Value>(bytes) {
            if memory_bytes(path, &item).as_deref() == Some(bytes) {
                return Encoded {
                    content: serde_json::json!({ "path": path, "item": item }),
                    file: None,
                };
            }
        }
    }
    let text = std::str::from_utf8(bytes)
        .ok()
        .filter(|t| t.len() <= INLINE_MAX_BYTES && !t.contains('\0'));
    if let Some(text) = text {
        let mut content = serde_json::json!({ "path": path, "text": text });
        // The server lists a workspace under the name its description gives.
        if path == files::DESCRIPTION_FILE {
            if let Ok(file) = files::parse_description(bytes) {
                content["name"] = serde_json::Value::String(file.name);
            }
        }
        return Encoded {
            content,
            file: None,
        };
    }
    let digest: [u8; 32] = Sha256::digest(bytes).into();
    let sha256 = Sha256Hex::from_digest(&digest);
    let size = bytes.len() as u64;
    Encoded {
        content: serde_json::json!({ "path": path, "sha256": sha256.0, "bytes": size }),
        file: Some((sha256, size)),
    }
}

/// A received item's bytes, or the file to fetch.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Decoded {
    Bytes(Vec<u8>),
    File { sha256: Sha256Hex, bytes: u64 },
}

/// The path and bytes of a received item; `None` when its path is not one this build shares, when it
/// is not the path the item's id stands for, or when the content has none of the three shapes.
pub(crate) fn decode(
    key: WorkspaceId,
    id: TeamItemId,
    content: &serde_json::Value,
) -> Option<(String, Decoded)> {
    let path = content.get("path")?.as_str()?;
    if !path_ok(path) || kind_of(path).is_none() || item_id(key, path) != id {
        return None;
    }
    let decoded = if let Some(item) = content.get("item") {
        Decoded::Bytes(memory_bytes(path, item)?)
    } else if let Some(text) = content.get("text").and_then(|t| t.as_str()) {
        Decoded::Bytes(text.as_bytes().to_vec())
    } else {
        let bytes = content.get("bytes")?.as_u64()?;
        if bytes > files::TEAM_RESULT_MAX_BYTES {
            return None;
        }
        Decoded::File {
            sha256: Sha256Hex::parse(content.get("sha256")?.as_str()?).ok()?,
            bytes,
        }
    };
    Some((path.to_owned(), decoded))
}
