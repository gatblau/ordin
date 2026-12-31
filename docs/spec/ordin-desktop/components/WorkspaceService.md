# SPEC: Workspace Service

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved (user, January 2026; Phase 6 passed) · amended January 2026 (ADR-102) · amended January 2026 (ADR-103) · amended January 2026 (ADR-106; promoted to Approved by the user January 2026) · amended January 2026 (the SharePoint item types are named `SharePointItem`, `SharePointItemRef` and `SharePointVersion`, apart from the Confluence Adapter's `RemoteItem` family, so each has one name in the generated screen types) · amended 2026-01-10 (automatic Confluence publishing off where an agent that can run commands may change a linked folder, SA-WS-AUTO-01 to 03; approved by the user on 2026-01-10; G-AUTO-1 closed by ServiceApi.md SVC-AUTO-1 and ScreensModule.md SM-SF-7 and SM-SF-10, Approved by the user 2026-01-10) · amended January 2026 (folder paths in their plain form on Windows; Approved by the user 2026-01-29) · amended January 2026 (a team workspace: the results folder, links from a description, waiting grants, WS-TW-1 to WS-TW-9, ADR-121; Approved by the user January 2026) · amended 2026-02-26 (ADR-128, autonomous decisions; Approved by the user 2026-02-26) · amended 2026-02-28 (links filed in the own folder's folders, WS-LF-1 to WS-LF-9; Approved) · amended 2026-02-28 (the Documents tree as groups, WS-GR-1 to WS-GR-13, ADR-130; Approved) · amended 2026-12-06 (workflows may commit to their own branch, WS-CC-1 to WS-CC-6; Approved by the user 2026-12-06) · amended 2026-12-06 (one link by id, WS-LINK-1; Approved by the user 2026-12-06)
> **Mode:** greenfield
> **derivedFromHld:** 0.99.14
> **Crate:** `ordin-workspaces` · **Build phase:** 6 · **Programs:** D P
> **Dependencies:** File Service, Confluence Adapter, SharePoint Adapter, Jira Adapter (amended January 2026, ADR-106), Rules Engine, Journal

## Table of contents

- [Purpose](#purpose)
- [Approach](#approach)
- [Shared Context](#shared-context)
- [Public Interface](#public-interface)
- [Internal Logic](#internal-logic)
- [Data Model](#data-model)
- [Error Table](#error-table)
- [Acceptance Criteria (Gherkin)](#acceptance-criteria-gherkin)
- [Performance / Security / Observability](#performance--security--observability)
- [Gaps](#gaps)
- [Amendment January 2026 — Slack for working together (ADR-102)](#amendment-january-2026--slack-for-working-together-adr-102)
- [Amendment January 2026 — Team knowledge (ADR-103)](#amendment-january-2026--team-knowledge-adr-103)
- [Amendment January 2026 — Jira issues and handovers (ADR-106)](#amendment-january-2026--jira-issues-and-handovers-adr-106)
- [Amendment 2026-01-10 — Automatic Confluence publishing and agents that can run commands](#amendment-2026-01-10--automatic-confluence-publishing-and-agents-that-can-run-commands)
- [Amendment January 2026 — Linked folders in their plain form on Windows](#amendment-november-2026--linked-folders-in-their-plain-form-on-windows)

Line references: `02:N` is `docs/design/ordin-desktop/02-architecture.md` line N; `03:N`, `04:N`, `10:N`, `11:N` likewise; `09 ADR-0NN` is an ADR in `09-decisions.md`; `2C` is `docs/spec/ordin-desktop/phase-2c-shared-types-*.md`; `1D` is `phase-1-analysis.md` §1D; `B7 contract` is the batch's shared contract sheet whose decisions are restated here.

## Purpose

The Workspace Service keeps the person's workspaces (02:730, 09 ADR-025): each is a named piece of work holding a set of **source links** — local folders, git repository folders, SharePoint locations and Confluence locations — with a local working copy of what has been read from the remote ones (09 ADR-029). It creates, renames, archives, moves to ordin's Bin, restores and deletes workspaces (UX-A68); adds and removes places and links; reads SharePoint and Confluence links into the working copy through their adapters; records each **folder grant** of an agent instance or crew in a workspace, so a grant in one workspace gives nothing in another; keeps Confluence links to linked folders and the email links and email grants the Mail Service enforces; tracks the state of each working-copy item that the Push Service sends back; and, when a workspace opens, at start and every 15 minutes, asks the adapters what changed at the origins (A-25). It is the authority for whether a workspace is active when a task, crew run or conversation starts in it (02:732).

## Approach

The service owns the workspace tables and drives its dependencies in one direction: it calls the File Service (places, working-copy writes, grant hand-off) and the two adapters, and they never call it (2B-2 D2). Approval decisions on Confluence links come back as Journal events, delivered to this service's `EventSink`, which the program registers with `Journal::subscribe` (2B-1 rule 4). Working-copy items follow 2C's state machine with the two transitions HLD 04:85 adds in revision 0.49.0 (Internal Logic 6.3). Rejected: storing grants in the File Service (2C and 1D 2C-pass item 4 give grants to this service; one owner per table, 2B-1 rule 5); fetching remote content only when first opened (search and previews need content on the computer, A-22, so content up to a budget is read in the background, *assumed here*).

## Shared Context

### Identifiers, time and paging (2C part 1 *Conventions*; SA-PAGE-01)

```rust
pub struct Timestamp(pub chrono::DateTime<chrono::Utc>);    // RFC 3339, UTC, ms, `Z`
// UUIDv7 newtypes (36-character lowercase strings; ID_NOT_UUIDV7):
pub struct WorkspaceId(pub uuid::Uuid);     pub struct PlaceId(pub uuid::Uuid);
pub struct FolderGrantId(pub uuid::Uuid);   pub struct SourceLinkId(pub uuid::Uuid);
pub struct WorkingCopyItemId(pub uuid::Uuid); pub struct ConfluenceLinkId(pub uuid::Uuid);
pub struct EmailLinkId(pub uuid::Uuid);     pub struct EmailGrantId(pub uuid::Uuid);
pub struct AgentInstanceId(pub uuid::Uuid); pub struct CrewCharterId(pub uuid::Uuid);
pub struct ApprovalId(pub uuid::Uuid);      pub struct RunId(pub uuid::Uuid);
pub struct TelegramGrantId(pub uuid::Uuid);
pub struct SlackGrantId(pub uuid::Uuid);
```

### Domain types owned here (2C part 1, copied unchanged)

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub own_folder_place_id: PlaceId,
    pub state: WorkspaceState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved_to_bin_at: Option<Timestamp>,
    pub created_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceState { Active, Archived, InBin }

/// Membership of a place in a workspace (a place may belong to several, 04:65).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorkspacePlace { pub workspace_id: WorkspaceId, pub place_id: PlaceId, pub added_at: Timestamp }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FolderGrant {
    pub id: FolderGrantId,
    pub workspace_id: WorkspaceId,
    pub grantee: Grantee,
    pub place_id: PlaceId,
    pub access: FolderAccess,
    pub granted_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Grantee {
    AgentInstance { agent_instance_id: AgentInstanceId },
    Crew { crew_charter_id: CrewCharterId },
}
/// "can't use" is the absence of a grant (04:61).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderAccess { Read, ReadAndChange }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SourceLink {
    pub id: SourceLinkId,
    pub workspace_id: WorkspaceId,
    pub kind: SourceLinkKind,
    pub origin_location: String,
    pub display_name: String,
    /// Local and repository folders; SharePoint and Confluence links once their working copy exists (2C C-9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_id: Option<PlaceId>,
    pub state: SourceLinkState,
    pub added_at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_read_at: Option<Timestamp>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// `GitRemote` is the 2C addition of closing decision K21 (SA-CLOSE-03).
/// `JiraIssue`: one Jira Cloud issue, read only (amended January 2026, ADR-106; amendment §J).
pub enum SourceLinkKind { LocalFolder, GitRepositoryFolder, SharepointLocation, ConfluenceLocation, GitRemote, JiraIssue }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceLinkState { Proposed, Active }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorkingCopyItem {
    pub id: WorkingCopyItemId,
    pub source_link_id: SourceLinkId,
    pub origin_path: String,
    /// Version or change time at the origin when read (A-25).
    pub origin_version_read: String,
    pub local_version: u32,
    pub state: WorkingCopyState,
    pub read_at: Timestamp,
    /// Jira issue items only: when Jira reported a newer version that has not been read yet (amendment §J.4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_newer_at: Option<Timestamp>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkingCopyState { Read, Changed, AwaitingPush, Pushed, OriginChanged }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConfluenceLink {
    pub id: ConfluenceLinkId,
    pub workspace_id: WorkspaceId,
    pub place_id: PlaceId,
    pub folder: String,
    pub confluence_space: String,
    pub parent_page_id: String,
    pub audience: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approval_id: Option<ApprovalId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub approved_at: Option<Timestamp>,
    pub state: ConfluenceLinkState,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfluenceLinkState { Proposed, Active, Paused }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EmailLink {
    pub id: EmailLinkId,
    pub workspace_id: WorkspaceId,
    pub kind: EmailLinkKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder_or_label: Option<String>,
    pub addresses: Vec<String>,
    pub domains: Vec<String>,
    pub display_name: String,
    pub state: EmailLinkState,
    pub added_at: Timestamp,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_checked_at: Option<Timestamp>,
    pub new_since_last_looked: u32,
    pub imap_folders: Vec<ImapFolderState>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailLinkKind { FolderOrLabel, PeopleAndDomains }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailLinkState { Proposed, Active }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ImapFolderState { pub folder: String, pub uid_validity: u32, pub highest_uid: u32 }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EmailGrant {
    pub id: EmailGrantId,
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: EmailAccess,
    pub granted_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailAccess { ReadEmail, ReadAndDraftEmail }

/// 2C TelegramGrant (amended January 2026, decision 80: C-25).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TelegramGrant {
    pub id: TelegramGrantId,
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: TelegramAccess,
    pub granted_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TelegramAccess { ReadTelegram, ReadAndDraftTelegram }
/// 2C SlackGrant (ADR-102).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SlackGrant {
    pub id: SlackGrantId,
    pub workspace_id: WorkspaceId,
    pub agent_instance_id: AgentInstanceId,
    pub access: SlackAccess,
    pub granted_at: Timestamp,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlackAccess { ReadSlack, ReadAndDraftSlack }

/// 2C ShareHost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareHost { Github, Gitlab }
```

Validation and state tables carried from 2C (codes are 2C's):

| Entity | Rule | Error code |
|---|---|---|
| Workspace.name | 1–80 chars after trimming; unique among workspaces not in the Bin (LD-24) | `WS_NAME_EMPTY`, `WS_NAME_TOO_LONG`, `WS_NAME_DUPLICATE` |
| Workspace.moved_to_bin_at | present iff `state = in_bin` | `WS_BIN_MISMATCH` |
| FolderGrant (workspace_id, grantee, place_id) | unique | `GRANT_DUPLICATE` |
| FolderGrant.place_id | a member of the workspace | `GRANT_PLACE_NOT_IN_WORKSPACE` |
| SourceLink.origin_location | 1–2048 bytes | `SRC_LOCATION_INVALID` |
| SourceLink.display_name | 1–120 chars | `SRC_NAME_INVALID` |
| SourceLink.place_id | required when kind ∈ {local_folder, git_repository_folder}; allowed when kind ∈ {sharepoint_location, confluence_location}, naming the link's working copy, a place of kind `working_copy` (2C C-9) | `SRC_PLACE_MISMATCH` |
| SourceLink (workspace_id, kind, origin_location) | unique | `SRC_DUPLICATE` |
| WorkingCopyItem.origin_path | 1–2048 bytes | `WCI_PATH_INVALID` |
| WorkingCopyItem (source_link_id, origin_path) | unique | `WCI_DUPLICATE` |
| WorkingCopyItem.origin_version_read | 1–256 chars | `WCI_VERSION_INVALID` |
| ConfluenceLink.confluence_space | 1–255 chars | `CFL_SPACE_INVALID` |
| ConfluenceLink.parent_page_id | 1–64 digits | `CFL_PARENT_INVALID` |
| ConfluenceLink.audience | 1–500 chars | `CFL_AUDIENCE_INVALID` |
| ConfluenceLink approval_id, approved_at | present for `active` and `paused` | `CFL_NOT_APPROVED` |
| EmailLink kind = folder_or_label | `folder_or_label` 1–255 chars, lists empty | `MAIL_LINK_FIELDS_MISMATCH` |
| EmailLink kind = people_and_domains | ≥ 1 address or domain, no folder | `MAIL_LINK_FIELDS_MISMATCH` |
| EmailLink.addresses | RFC 5321, ≤ 254 chars each, ≤ 200 | `MAIL_ADDRESS_INVALID` |
| EmailLink.domains | DNS name ≤ 253 chars, ≤ 100 | `MAIL_DOMAIN_INVALID` |
| EmailLink.imap_folders | 32-bit unsigned values | `MAIL_IMAP_STATE_INVALID` |
| EmailGrant (workspace_id, agent_instance_id) | unique | `MAIL_GRANT_DUPLICATE` |

State machines (2C): Workspace — `active ⇄ archived`; `active, archived → in_bin` (removed); `in_bin → active` (restored); `in_bin →` row deleted (deleted in the Bin or Bin emptied). SourceLink and EmailLink — `→ proposed → active`; `proposed →` deleted (declined); `active →` deleted (removed after confirmation). ConfluenceLink — `→ proposed → active` (approved); `active ⇄ paused`; `active, paused →` deleted (removed; no Confluence page deleted). WorkingCopyItem — `→ read`; `read → changed` (agent edits); `changed → awaiting_push`; `awaiting_push → pushed`; `awaiting_push → origin_changed` (origin newer); `origin_changed, pushed → read` (re-read); and, from HLD 04:85 (revision 0.49.0), `awaiting_push → changed` (push rejected, changes kept) and `pushed → read → changed` (a change after a push).

### Types of the adapters and the File Service used here (provider text is authoritative; R6, R7)

```rust
// ordin-files
pub struct Place { pub id: PlaceId, pub friendly_name: String, pub path: String, pub kind: PlaceKind, pub added_at: Timestamp }
/// 2C as amended by decision 80 (C-9).
pub enum PlaceKind { PersonsFolder, WorkspaceFolder, AgentFolder, WorkingCopy, CodingTaskWorktree }
pub struct AddPlace { pub path: std::path::PathBuf, pub friendly_name: Option<String>, pub kind: PlaceKind }
pub struct PlaceChange { pub place_id: PlaceId, pub path: String, pub change: PlaceChangeKind,
                         pub observed_at: Timestamp, pub by_ordin: bool,
                         /// The version recorded for this change; absent when none was written.
                         pub version: Option<u32>,
                         /// The origin of that version; absent exactly when `version` is absent.
                         pub origin: Option<FileVersionOrigin> }
pub enum PlaceChangeKind { Created, Modified, Removed, Renamed { from: String } }
impl FileService {
    pub async fn add_place(&self, req: AddPlace) -> Result<Place, FileError>;        // FileError::PlaceExists { existing } = reuse
    pub async fn remove_place(&self, place_id: PlaceId) -> Result<(), FileError>;
    pub async fn place(&self, place_id: PlaceId) -> Result<Place, FileError>;
    pub async fn places(&self, ids: &[PlaceId], include_hidden: bool) -> Result<Vec<Place>, FileError>;
    pub async fn publish_grants(&self, workspace_id: WorkspaceId, grants: Vec<FolderGrant>) -> Result<(), FileError>;
    pub async fn store_fetched(&self, place_id: PlaceId, path: &str, bytes: Vec<u8>,
                               changed_by: Option<String>, changed_at: Timestamp) -> Result<Sha256Hex, FileError>;
    pub async fn held_edits(&self, place_ids: &[PlaceId]) -> Result<Vec<HeldEdit>, FileError>;
    pub async fn watch(&self, place_ids: &[PlaceId]) -> Result<(), FileError>;
    pub async fn unwatch(&self, place_ids: &[PlaceId]);
    pub fn subscribe_changes(&self) -> tokio::sync::broadcast::Receiver<PlaceChange>;
    /// Used by `save_to_inbox` and `save_generated` (SA-CLOSE-02).
    pub async fn write_version(&self, w: WriteVersion) -> Result<FileVersion, FileError>;
}
pub struct WriteVersion { pub place_id: PlaceId, pub path: String, pub bytes: Vec<u8>,
                          pub origin: FileVersionOrigin, pub expected_hash: Option<Sha256Hex> }
// FileVersionOrigin { Person, Run { run_id, tool }, ArtCraftEdit { app } } (2C).
// `FileError` is the File Service's enum (`FILE_*` codes); this service reads `code()` and `retryable()`.

// ordin-sharepoint and ordin-confluence (each crate defines its own types of these names)
impl SharePointAdapter {
    pub fn origin_location(loc: &SharePointLocation) -> String;
    pub async fn resolve_origin(&self, origin_location: &str) -> Result<SharePointLocation, SharePointError>;
    /// `Cursor` and `Page` are `ordin_types`' (2C C-15).
    pub async fn list_children(&self, loc: &SharePointLocation, cursor: Option<Cursor>) -> Result<Page<SharePointItem>, SharePointError>;
    pub async fn fetch(&self, item: &SharePointItemRef) -> Result<FetchedItem, SharePointError>;
    pub async fn track_link(&self, link: &SourceLink) -> Result<(), SharePointError>;
    pub async fn untrack_link(&self, link: SourceLinkId) -> Result<(), SharePointError>;
    pub async fn check_changes(&self, link: &SourceLink) -> Result<Vec<OriginChange>, SharePointError>;
}
impl ConfluenceAdapter {
    // the same seven reading methods over ConfluenceLocation (`list_children` takes `Option<Cursor>`), plus:
    pub async fn audience(&self, loc: &ConfluenceLocation) -> Result<Audience, ConfluenceError>;
    pub async fn request_link_approval(&self, link: &ConfluenceLink, place: &Place, workspace: &Workspace) -> Result<ApprovalId, ConfluenceError>;
    pub async fn sync_linked_folder(&self, link: &ConfluenceLink, place: &Place) -> Result<LinkSyncReport, ConfluenceError>;
    pub async fn forget_link(&self, link: ConfluenceLinkId) -> Result<(), ConfluenceError>;
}
// SharePointItem | RemoteItem { item, name|title, path, is_folder|has_children, size_bytes, version }; FetchedItem { item, bytes, version };
// SharePointVersion | RemoteVersion { tag, changed_at, changed_by, .. }; OriginChange { source_link_id, origin_path, new_version, changed_by, changed_at, removed }.
// Error mapping used here, on each adapter error's `code()`: SP_/CONF_ SIGN_IN_NEEDED, NOT_CONFIGURED, ACCESS_DENIED,
// NOT_FOUND, TOO_LARGE, UNAVAILABLE, THROTTLED (Internal Logic 3.5).
```

### Rules Engine and Journal interfaces used here (provider text is authoritative; R3, R5)

```rust
// ordin-rules (RulesEngine.md *The engine*): a concrete type, held as `Arc<ordin_rules::RulesEngine>`.
impl RulesEngine {
    /// Whether a folder may never become a place; called for each own folder and each dropped or picked folder.
    pub fn is_protected_location(&self, path: &std::path::Path) -> bool;
}

// ordin-journal (JournalAndArtefactStore.md): a concrete type, cheap to clone; no trait object.
pub type MigrationStep = (i64, &'static str, &'static str);      // (version, description, SQL)
pub struct ModuleMigrations { pub module: &'static str,
                              pub sqlite: &'static [MigrationStep], pub postgres: &'static [MigrationStep] }
pub struct NewJournalEntry { pub kind: String, pub component: String, pub run_id: Option<RunId>,
                             pub crew_run_id: Option<CrewRunId>, pub workspace_id: Option<WorkspaceId>,
                             pub summary: String, pub data: serde_json::Value }
pub struct JournalEvent { pub backend: uuid::Uuid, pub seq: u64, pub at: Timestamp,
                          pub kind: String, pub data: serde_json::Value }
impl Journal {
    pub fn datastore(&self) -> &Datastore;            // D4: this crate's tables live in the Journal's datastore
    pub async fn append_entry(&self, entry: NewJournalEntry) -> Result<JournalEntry, JournalError>;
    pub async fn append_event(&self, kind: &str, data: serde_json::Value) -> Result<JournalEvent, JournalError>;
    pub async fn events_since(&self, after_seq: u64, limit: u32) -> Result<Vec<JournalEvent>, JournalError>;
    pub fn last_seq(&self) -> u64;
    /// Removes reports and dashboards of a removed workspace.
    pub async fn forget_workspace(&self, workspace_id: WorkspaceId) -> Result<u64, JournalError>;
}
impl Datastore { pub fn sqlite(&self) -> Option<&sqlx::SqlitePool>; }
#[async_trait::async_trait]
pub trait EventSink: Send + Sync {
    fn name(&self) -> &'static str;
    async fn deliver(&self, event: &JournalEvent);
    async fn lagged(&self, next_seq: u64);
}
// 2C wire: `EventKind::{ApprovalDecided, WorkspaceChanged}` with `as_str()`/`parse()`;
// `ServiceEvent::ApprovalDecided { approval_id: ApprovalId, state: ApprovalState, decided_on: String }`;
// `ApprovalState { Pending, Approved, Rejected, Expired }`. `JournalError` implements `CodedError`.
```

The Approval Service is not in this crate's 2B-3 dependency list, so decisions are matched by the `approval_id` the service stored on the Confluence link row when the Confluence Adapter returned it; nothing else is read from the Approval Service.

### Constants (*chosen here* unless cited)

| Constant | Value |
|---|---|
| `CHECK_INTERVAL` | 15 minutes while ordin runs (A-36, A-37 analogue; B7 contract D-8) |
| `CHECK_CONCURRENCY` | 2 links at a time across workspaces |
| `FETCH_CONCURRENCY` | 4 items at a time per link |
| `LINK_MAX_ITEMS` | 100,000 files and 20 folder levels per link (A-21) |
| `LINK_READ_BUDGET` | 5 GiB of content per remote link; items beyond are listed in the link's progress as not read and read on first use *(assumed here; bounds disk use)* |
| `OWN_FOLDER_ROOT` | `<Documents>/ordin/` where `<Documents>` is `$HOME/Documents` on macOS and Linux and `%USERPROFILE%\Documents` on Windows *(assumed here; A-23 names "the person's Documents")* |
| `WORKING_COPY_ROOT` | `<documents>/ordin/Linked copies/<source_link_id>/` (WS-WC-1; before it, `<app data root>/working-copies/<source_link_id>/`, B7 contract D-5) |
| `LINKED_FOLDER_DEBOUNCE` | 5 s after the last change in a linked folder before `sync_linked_folder` |
| `INBOX_FOLDER` | `Inbox/` in the workspace's own folder: files the person sends in a chat (SA-CLOSE-02) |
| `RESULTS_FOLDER` | `Results/` in the workspace's own folder: files made for a chat reply (SA-CLOSE-02) |
| `SAVED_FILE_MAX_BYTES` | 100 MiB per saved file *(chosen here; above the chat channels' receive limits)* |

### Reconciliation assumptions

- **SA-CLOSE-01** (*chosen here*; closing decisions K21, K22) — 2C's WorkingCopyItem transition table carries `awaiting_push → changed` and `pushed → read` (HLD 04:85, 0.49.0), which Internal Logic 6.3 applies; the Journal's caller table lists this service for `append_event`, `events_since` and `last_seq`.
- **SA-CLOSE-02** (*chosen here*; closing decision K18) — `save_to_inbox` and `save_generated` write through the File Service into the workspace's own folder (`Inbox/` and `Results/`), so the File Service keeps the versions and the tree shows the files; `origin_changes_since` reads the origin changes already stored on working-copy items.
- **SA-CLOSE-03** (*chosen here*; closing decision K21) — `LinkLocation::GitRemote { url, branch, path }` links a repository folder without a local clone, for a handover's Git place and Git result links. It is a link only: no place, no working copy, no grant, no watch, no origin check; the tree shows it with the repository's web address, which the screens open in the browser.
- **SA-RECON-01** — The Workspace Service owns `working_copy_items` and their states, including items of local and git folder links (R12, Internal Logic 6.7); the Push Service reaches them through its `WorkingCopyStore`, which the program implements over `working_copy_entry`, `set_working_copy_state` and `subscribe_working_copy_changes` (D3), so this crate has no Push Service edge.
- **SA-RECON-02** — Rules Engine, File Service, Journal and the adapters are used through their own published names and concrete types (R3, R5, R6): `ordin_rules::RulesEngine::is_protected_location`, the concrete `Journal` with `append_entry`, `append_event`, `forget_workspace` and `MigrationStep` tuples, and adapter errors read through `code()`.
- **SA-RECON-03** — This crate's tables live in the Journal's `Datastore` (D4, R20); the program hands it no separate pool.
- **SA-RECON-04** — Journal events reach this service through its own `EventSink` implementation registered by the program; there is no `EventEnvelope` broadcast receiver (Journal reconciliation row 15).
- **SA-RECON-05** — Service API command names are this module's own, adopted by the catalogue (R1); `workspace_changed` is emitted with `EventKind::WorkspaceChanged` (2C wire).
- **SA-RECON-06** — `PlaceKind::WorkingCopy`, `PlaceKind::CodingTaskWorktree` and `SourceLink.place_id` on SharePoint and Confluence links are 2C's as amended (C-9); `Page` and `Cursor` are `ordin_types`' (C-15).
- **SA-RECON-07** — SharePoint and Confluence writes are bracketed as external actions by the adapters alone (single bracket); this service writes nothing to an origin.

## Public Interface

Error prefix: `WS_` for this component's own codes; the 2C validation codes above.

```rust
pub struct WorkspaceDeps {
    /// Also the source of this crate's `Datastore` (`journal.datastore()`, D4).
    pub journal: ordin_journal::Journal,
    pub rules: std::sync::Arc<ordin_rules::RulesEngine>,
    pub files: std::sync::Arc<FileService>,
    pub sharepoint: std::sync::Arc<SharePointAdapter>,
    pub confluence: Option<std::sync::Arc<ConfluenceAdapter>>,   // None on the personal server (2B-3: Confluence is D only)
    /// None on the personal server: Jira is D only (amended January 2026, ADR-106).
    pub jira: Option<std::sync::Arc<ordin_jira::JiraAdapter>>,
    pub data_root: std::path::PathBuf,
    pub documents_dir: std::path::PathBuf,
    /// True in `ordin-server` (personal profile): folders on the person's computer cannot be linked there.
    pub on_server: bool,
}

pub struct WorkspaceService { /* private */ }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceListFilter { Active, Archived, InBin, NotInBin }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkLocation {
    LocalFolder { path: String },
    GitRepositoryFolder { path: String },
    Sharepoint { location: SharePointLocation },
    Confluence { location: ConfluenceLocation },
    /// A folder of a GitHub or GitLab repository, linked without a local clone (2C addition, K21;
    /// SA-CLOSE-03). `url` `https://<host>/<owner>/<name>(.git)?` or `git@<host>:<owner>/<name>(.git)?`;
    /// `branch` 1–255 characters; `path` relative to the repository root, "" for the root, ≤ 1,024 bytes, no `..`.
    GitRemote { url: String, branch: String, path: String },
    /// A Jira Cloud issue address as the person pasted or picked it (amended January 2026, ADR-106; amendment §J.1).
    JiraIssue { address: String },
}

/// A file this service saved in a workspace's own folder (SA-CLOSE-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlaceFileRef {
    pub place_id: PlaceId,
    pub relative_path: String,
    /// "<workspace name> › Inbox › <file name>", for the reply that names where the file went.
    pub display_path: String,
}

/// Where a file saved with `save_to_inbox` came from (SA-CLOSE-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InboxOrigin { Chat { channel: ChannelKind } }   // 2C `ChannelKind { Telegram, Slack }`

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LinkProgress {
    pub source_link_id: SourceLinkId,
    pub listed: u64,
    pub read: u64,
    pub not_read: u64,         // beyond LINK_READ_BUDGET or failed
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OpenReport {
    pub workspace: Workspace,
    pub origin_changes: u32,       // changes found by the adapters at this open
    pub checks_failed: Vec<SourceLinkId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BinImpact {
    /// Documents changed here and not yet sent back (working-copy items not `read`/`pushed`, and held edits).
    pub unsent_changes: u32,
    pub documents: Vec<String>,   // display names, at most 10
}

/// What the Push Service needs about one working-copy item (through the program's `WorkingCopyStore`, R12).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorkingCopyEntry {
    pub item: WorkingCopyItem,
    pub workspace_id: WorkspaceId,
    pub link_kind: SourceLinkKind,
    /// The link's `origin_location` (SharePoint `graph:drives/<drive>/items/<item>` form, Confluence origin form).
    pub origin_location: String,
    pub display_name: String,
    /// The working-copy place and the item's path in it; the bytes and versions are the File Service's.
    /// For a local or git folder link this is the folder's own place: the folder is its own working copy.
    pub place_id: PlaceId,
    pub relative_path: String,
    /// Git folder links only: the branch checked out when the item was recorded, and the repository
    /// (`None` when its `origin` remote is not on GitHub or GitLab, Internal Logic 10.2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git_branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<LinkedRepository>,
}

/// The origin version this service last recorded for an item (Internal Logic 6.4, 7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OriginVersion {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_at: Option<Timestamp>,
}

/// Broadcast when an origin check records a new origin version for an item.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OriginChanged {
    pub workspace_id: WorkspaceId,
    pub source_link_id: SourceLinkId,
    pub link_kind: SourceLinkKind,
    pub origin_path: String,
    pub version: OriginVersion,
    /// True when the item was removed at its origin.
    pub removed: bool,
}

/// A linked git repository folder whose `origin` remote is on GitHub or GitLab (Internal Logic 10.2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct LinkedRepository {
    pub source_link_id: SourceLinkId,
    pub host: ShareHost,               // 2C `ShareHost { Github, Gitlab }`
    /// `owner/name` (2C repository rule).
    pub repository: String,
    /// The remote's host name, e.g. "github.com" or "gitlab.example.com".
    pub host_name: String,
    pub place_id: PlaceId,
}

/// The facts of one workspace that Ordin's seed needs (OrdinHost X-7).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorkspaceSummary {
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub state: WorkspaceState,
    /// Display names of the workspace's places and active links, in the tree's order.
    pub places: Vec<String>,
    pub repositories: Vec<LinkedRepository>,
}

pub struct NewEmailLink {
    pub kind: EmailLinkKind,
    pub folder_or_label: Option<String>,
    pub addresses: Vec<String>,
    pub domains: Vec<String>,
    pub display_name: String,
}

/// Registered by the program with the Journal's `MigrationRegistry` (R3): module `workspaces`,
/// `sqlite: &[(1, "workspace tables", <the Data Model SQL>)]`, `postgres: &[]`.
pub fn migrations() -> ModuleMigrations;

/// The program registers it with `Journal::subscribe` (name `"workspaces"`); Internal Logic 8.3.
#[async_trait::async_trait]
impl ordin_journal::EventSink for WorkspaceService { /* name, deliver, lagged */ }

impl WorkspaceService {
    /// Fails with `WS_DATASTORE_UNAVAILABLE` when the Journal's datastore is not SQLite (this module does not
    /// run in the agent profile).
    pub async fn new(deps: WorkspaceDeps) -> Result<std::sync::Arc<WorkspaceService>, WorkspaceError>;
    /// Publishes every non-bin workspace's grants, watches their places, tracks links without state,
    /// runs the start-up origin check, subscribes to File Service changes, starts the 15-minute timer.
    pub async fn start(self: &std::sync::Arc<Self>) -> Result<(), WorkspaceError>;
    pub async fn shutdown(&self);

    // Workspaces
    pub async fn create(&self, name: String) -> Result<Workspace, WorkspaceError>;
    pub async fn rename(&self, id: WorkspaceId, name: String) -> Result<Workspace, WorkspaceError>;
    pub async fn archive(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    pub async fn restore(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    pub async fn bin_impact(&self, id: WorkspaceId) -> Result<BinImpact, WorkspaceError>;
    pub async fn move_to_bin(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    pub async fn restore_from_bin(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    pub async fn delete_from_bin(&self, id: WorkspaceId) -> Result<(), WorkspaceError>;
    pub async fn empty_bin(&self) -> Result<u32, WorkspaceError>;
    pub async fn get(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    pub async fn list(&self, filter: WorkspaceListFilter) -> Result<Vec<Workspace>, WorkspaceError>;
    /// A task, crew run or conversation may start only in an active workspace.
    pub async fn ensure_active(&self, id: WorkspaceId) -> Result<Workspace, WorkspaceError>;
    pub async fn open(&self, id: WorkspaceId) -> Result<OpenReport, WorkspaceError>;
    pub async fn close(&self, id: WorkspaceId);

    // Places and links
    pub async fn places(&self, id: WorkspaceId) -> Result<Vec<Place>, WorkspaceError>;
    pub async fn source_links(&self, id: WorkspaceId) -> Result<Vec<SourceLink>, WorkspaceError>;
    pub async fn propose_link(&self, id: WorkspaceId, location: LinkLocation, display_name: Option<String>) -> Result<SourceLink, WorkspaceError>;
    pub async fn confirm_link(&self, link: SourceLinkId) -> Result<SourceLink, WorkspaceError>;
    pub async fn decline_link(&self, link: SourceLinkId) -> Result<(), WorkspaceError>;
    /// **Add** on the Add to this workspace screen: propose and confirm in one step.
    pub async fn add_link(&self, id: WorkspaceId, location: LinkLocation, display_name: Option<String>) -> Result<SourceLink, WorkspaceError>;
    pub async fn remove_link(&self, link: SourceLinkId) -> Result<(), WorkspaceError>;
    pub async fn link_progress(&self, link: SourceLinkId) -> Result<LinkProgress, WorkspaceError>;
    /// Reads one item that was listed but not read (budget), on first use.
    pub async fn read_item(&self, link: SourceLinkId, origin_path: &str) -> Result<WorkingCopyItem, WorkspaceError>;

    // Working copy (this service owns `working_copy_items`, R12; the Push Service sets push states
    // through the program's implementation of its `WorkingCopyStore`, because 2B-3 gives it no edge here)
    pub async fn working_copy_items(&self, link: SourceLinkId) -> Result<Vec<WorkingCopyItem>, WorkspaceError>;
    pub async fn working_copy_item(&self, id: WorkingCopyItemId) -> Result<WorkingCopyItem, WorkspaceError>;
    pub async fn working_copy_entry(&self, id: WorkingCopyItemId) -> Result<WorkingCopyEntry, WorkspaceError>;
    pub async fn set_working_copy_state(&self, id: WorkingCopyItemId, state: WorkingCopyState,
                                        origin_version: Option<String>) -> Result<WorkingCopyItem, WorkspaceError>;
    /// The id of each item that moves to `changed` (Internal Logic 6.2). Capacity 1,024.
    pub fn subscribe_working_copy_changes(&self) -> tokio::sync::broadcast::Receiver<WorkingCopyItemId>;

    // Origin versions (Knowledge Service freshness, reconciliation rows 675–676)
    /// The origin version last recorded for the item at `origin_path` of the workspace's active link of `link_kind`
    /// (`sharepoint_location` or `confluence_location`); `None` when no such item exists.
    pub async fn origin_version(&self, workspace_id: WorkspaceId, link_kind: SourceLinkKind,
                                origin_path: &str) -> Result<Option<OriginVersion>, WorkspaceError>;
    /// Capacity 1,024; a lagging receiver re-reads through `origin_version`.
    pub fn subscribe_origin_changes(&self) -> tokio::sync::broadcast::Receiver<OriginChanged>;
    /// The latest origin change recorded for each working-copy item since `since`, newest first, at most
    /// 1,000 (SA-CLOSE-02). `removed` is always false here (a removal is reported on the broadcast only).
    pub async fn origin_changes_since(&self, since: Timestamp) -> Result<Vec<OriginChanged>, WorkspaceError>;

    // Files saved by the Channel Gateway (SA-CLOSE-02)
    /// Saves a file the person sent in a chat into `Inbox/` of the workspace's own folder.
    pub async fn save_to_inbox(&self, ws: WorkspaceId, name: &str, bytes: bytes::Bytes,
                               origin: InboxOrigin) -> Result<PlaceFileRef, WorkspaceError>;
    /// Saves a file made for a chat reply by run `by` into `Results/` of the workspace's own folder.
    pub async fn save_generated(&self, ws: WorkspaceId, name: &str, bytes: bytes::Bytes,
                                by: RunId) -> Result<PlaceFileRef, WorkspaceError>;

    // Workspace notices for later modules (Handover Service, program → Ordin Host)
    /// The id of each workspace the person opens (`open`). Capacity 256.
    pub fn opened(&self) -> tokio::sync::broadcast::Receiver<WorkspaceId>;
    /// The id of each workspace deleted from the Bin (`delete_from_bin`, `empty_bin`). Capacity 256.
    pub fn deleted(&self) -> tokio::sync::broadcast::Receiver<WorkspaceId>;
    /// Each link `remove_link` removed, as (workspace, link), sent after the row is deleted. Capacity 256.
    /// (amended January 2026, ADR-103)
    pub fn links_removed(&self) -> tokio::sync::broadcast::Receiver<(WorkspaceId, SourceLinkId)>;
    /// Name, places, links and linked repositories (OrdinHost X-7).
    pub async fn summary(&self, id: WorkspaceId) -> Result<WorkspaceSummary, WorkspaceError>;
    pub async fn linked_repositories(&self, id: WorkspaceId) -> Result<Vec<LinkedRepository>, WorkspaceError>;

    // Grants
    /// `access = None` is "can't use": the grant is removed.
    pub async fn set_grant(&self, id: WorkspaceId, grantee: Grantee, place_id: PlaceId,
                           access: Option<FolderAccess>) -> Result<Option<FolderGrant>, WorkspaceError>;
    pub async fn grants(&self, id: WorkspaceId) -> Result<Vec<FolderGrant>, WorkspaceError>;
    /// Removes a grantee's grants in every workspace (agent instance removed, 04:61).
    pub async fn revoke_grantee(&self, grantee: Grantee) -> Result<u32, WorkspaceError>;

    // Confluence links (ADR-026)
    pub async fn propose_confluence_link(&self, id: WorkspaceId, place_id: PlaceId, folder: String,
                                         location: ConfluenceLocation) -> Result<ConfluenceLink, WorkspaceError>;
    pub async fn confluence_links(&self, id: WorkspaceId) -> Result<Vec<ConfluenceLink>, WorkspaceError>;
    pub async fn pause_confluence_link(&self, link: ConfluenceLinkId) -> Result<ConfluenceLink, WorkspaceError>;
    pub async fn resume_confluence_link(&self, link: ConfluenceLinkId) -> Result<ConfluenceLink, WorkspaceError>;
    pub async fn remove_confluence_link(&self, link: ConfluenceLinkId) -> Result<(), WorkspaceError>;

    // Email links and grants (ADR-070; the Mail Service enforces them)
    pub async fn propose_email_link(&self, id: WorkspaceId, link: NewEmailLink) -> Result<EmailLink, WorkspaceError>;
    pub async fn confirm_email_link(&self, link: EmailLinkId) -> Result<EmailLink, WorkspaceError>;
    pub async fn remove_email_link(&self, link: EmailLinkId) -> Result<(), WorkspaceError>;
    /// Every email link of the workspace, proposed and active; callers that need active links filter on `state`.
    /// The check fields come back empty (`last_checked_at: None`, `new_since_last_looked: 0`, `imap_folders: []`):
    /// the Mail Service owns them in `mail_link_check_state` (2C C-26) and fills them where it returns links.
    pub async fn email_links(&self, id: WorkspaceId) -> Result<Vec<EmailLink>, WorkspaceError>;
    pub async fn email_link(&self, link: EmailLinkId) -> Result<Option<EmailLink>, WorkspaceError>;
    /// Active workspaces holding at least one active email link.
    pub async fn active_workspaces_with_email(&self) -> Result<Vec<WorkspaceId>, WorkspaceError>;
    pub async fn set_email_grant(&self, id: WorkspaceId, agent: AgentInstanceId,
                                 access: Option<EmailAccess>) -> Result<Option<EmailGrant>, WorkspaceError>;
    pub async fn email_grants(&self, id: WorkspaceId) -> Result<Vec<EmailGrant>, WorkspaceError>;
    pub async fn email_grant(&self, id: WorkspaceId, agent: AgentInstanceId) -> Result<Option<EmailGrant>, WorkspaceError>;

    // Telegram grants (2C TelegramGrant, C-25; the Telegram Service enforces them)
    pub async fn set_telegram_grant(&self, id: WorkspaceId, agent: AgentInstanceId,
                                    access: Option<TelegramAccess>) -> Result<Option<TelegramGrant>, WorkspaceError>;
    pub async fn telegram_grants(&self, id: WorkspaceId) -> Result<Vec<TelegramGrant>, WorkspaceError>;
    pub async fn telegram_grant(&self, id: WorkspaceId, agent: AgentInstanceId) -> Result<Option<TelegramGrant>, WorkspaceError>;
    // Slack grants (2C SlackGrant; the Slack Service enforces them)
    pub async fn set_slack_grant(&self, id: WorkspaceId, agent: AgentInstanceId,
                                 access: Option<SlackAccess>) -> Result<Option<SlackGrant>, WorkspaceError>;
    pub async fn slack_grants(&self, id: WorkspaceId) -> Result<Vec<SlackGrant>, WorkspaceError>;
    pub async fn slack_grant(&self, id: WorkspaceId, agent: AgentInstanceId) -> Result<Option<SlackGrant>, WorkspaceError>;
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum WorkspaceError {
    #[error("WS_NOT_FOUND")] NotFound,
    #[error("WS_NOT_ACTIVE")] NotActive { state: WorkspaceState },
    #[error("WS_STATE_INVALID")] StateInvalid,
    #[error("WS_OWN_FOLDER_FAILED")] OwnFolderFailed,
    #[error("WS_LINK_NOT_FOUND")] LinkNotFound,
    #[error("WS_LINK_STATE_INVALID")] LinkStateInvalid,
    #[error("WS_NOT_A_REPOSITORY")] NotARepository,
    #[error("WS_PLACE_REFUSED")] PlaceRefused { cause: &'static str },
    #[error("WS_SOURCE_SIGN_IN_NEEDED")] SourceSignInNeeded,
    #[error("WS_SOURCE_NOT_CONFIGURED")] SourceNotConfigured,
    #[error("WS_SOURCE_ACCESS_DENIED")] SourceAccessDenied,
    #[error("WS_SOURCE_NOT_FOUND")] SourceNotFound,
    #[error("WS_SOURCE_UNAVAILABLE")] SourceUnavailable,
    #[error("WS_CONFLUENCE_UNAVAILABLE")] ConfluenceUnavailable,
    #[error("WS_ITEM_TOO_LARGE")] ItemTooLarge,
    #[error("WS_WORKING_COPY_TRANSITION_INVALID")] WorkingCopyTransitionInvalid { from: WorkingCopyState, to: WorkingCopyState },
    #[error("WS_GRANT_PUBLISH_FAILED")] GrantPublishFailed,
    #[error("WS_FILES_FAILED")] FilesFailed,
    #[error("WS_DATASTORE_UNAVAILABLE")] DatastoreUnavailable,
    #[error("WS_LOCAL_FOLDER_ON_SERVER")] LocalFolderOnServer,
    #[error("WS_WORKING_COPY_ITEM_NOT_FOUND")] WorkingCopyItemNotFound,
    #[error("WS_FILE_NAME_INVALID")] FileNameInvalid,
    #[error("WS_FILE_TOO_LARGE")] FileTooLarge,
    #[error("WS_GIT_REMOTE_INVALID")] GitRemoteInvalid,
    /// A 2C validation code (WS_NAME_*, SRC_*, WCI_*, GRANT_*, CFL_*, MAIL_*).
    #[error("{0}")] Invalid(&'static str),
}
impl WorkspaceError { pub fn code(&self) -> &'static str; pub fn retryable(&self) -> bool; }
```

### Service API commands (*chosen here*; SA-API-01)

| Command | Input | Result |
|---|---|---|
| `workspaces.create` | `{ "name" }` | `Workspace` |
| `workspaces.rename` | `{ "workspace_id", "name" }` | `Workspace` |
| `workspaces.archive` / `workspaces.restore` | `{ "workspace_id" }` | `Workspace` |
| `workspaces.bin_impact` | `{ "workspace_id" }` | `BinImpact` |
| `workspaces.move_to_bin` / `workspaces.restore_from_bin` | `{ "workspace_id" }` | `Workspace` |
| `workspaces.delete_from_bin` | `{ "workspace_id" }` | `{}` |
| `workspaces.empty_bin` | `{}` | `{ "deleted": u32 }` |
| `workspaces.list` | `{ "filter": WorkspaceListFilter }` | `Vec<Workspace>` |
| `workspaces.open` | `{ "workspace_id" }` | `OpenReport` |
| `workspaces.links` | `{ "workspace_id" }` | `Vec<SourceLink>` |
| `workspaces.add_link` | `{ "workspace_id", "location": LinkLocation, "display_name": string? }` | `SourceLink` |
| `workspaces.confirm_link` / `workspaces.decline_link` / `workspaces.remove_link` | `{ "source_link_id" }` | `SourceLink` / `{}` / `{}` |
| `workspaces.link_progress` | `{ "source_link_id" }` | `LinkProgress` |
| `workspaces.set_grant` | `{ "workspace_id", "grantee": Grantee, "place_id", "access": FolderAccess? }` | `FolderGrant?` |
| `workspaces.grants` | `{ "workspace_id" }` | `Vec<FolderGrant>` |
| `workspaces.propose_confluence_link` | `{ "workspace_id", "place_id", "folder", "location": ConfluenceLocation }` | `ConfluenceLink` |
| `workspaces.pause_confluence_link` / `workspaces.resume_confluence_link` / `workspaces.remove_confluence_link` | `{ "confluence_link_id" }` | `ConfluenceLink` / `ConfluenceLink` / `{}` |
| `workspaces.email_links` | `{ "workspace_id" }` | `Vec<EmailLink>` |
| `workspaces.add_email_link` | `{ "workspace_id", "kind", "folder_or_label"?, "addresses", "domains", "display_name" }` | `EmailLink` (proposed then confirmed) |
| `workspaces.remove_email_link` | `{ "email_link_id" }` | `{}` |
| `workspaces.set_email_grant` | `{ "workspace_id", "agent_instance_id", "access": EmailAccess? }` | `EmailGrant?` |
| `workspaces.set_telegram_grant` | `{ "workspace_id", "agent_instance_id", "access": TelegramAccess? }` | `TelegramGrant?` |
| `workspaces.telegram_grants` | `{ "workspace_id" }` | `Vec<TelegramGrant>` |
| `workspaces.set_slack_grant` | `{ "workspace_id", "agent_instance_id", "access": SlackAccess? }` | `SlackGrant?` |
| `workspaces.slack_grants` | `{ "workspace_id" }` | `Vec<SlackGrant>` |
| `workspaces.tree` | `{ "workspace_id" }` | `WorkspaceTree` (ServiceApi.md's type) — implemented by the program, which composes `get` and `places` here with the Package Catalogue's agents, the Ordin Host's workflows, dashboards and running items, the Knowledge Service's and Memory Service's counts and Home and Search's `needs_you` count (no dependency edge from this crate reaches them) |

These are the catalogue's names (R1; ServiceApi.md lists `workspaces.tree` with input `WorkspaceRef { workspace_id }`). Events: this service appends `workspace_changed { workspace_id }` through the Journal on each change the tree shows (Internal Logic 11).

`propose_link` and `confirm_link` are reached only through the Service API commands; the Ordin Host makes no link call (OrdinHost.md X-7), and the person's confirmation is the `confirm_link` command.

### Callers of the public interface (reconciliation §3)

| Item | Called by |
|---|---|
| `create`, `rename`, `archive`, `restore`, bin methods, `list`, `open`, link and grant methods, Service API commands | Service API catalogue (screens); `create` also Handover Service (`.id` of the result) |
| `get` | Knowledge Service, Team Knowledge Service (existence through `WS_NOT_FOUND`), Telegram Service (own folder through `own_folder_place_id`; existence through `WS_NOT_FOUND`), Mail Service, Handover Service (workspace names in `following`), Slack Service (existence through `WS_NOT_FOUND`, the workspace name on the link screen) |
| `list(filter)` | Home and Search (the program then fills `last_seen_at` with Home's `with_last_seen`) |
| `places` | Home and Search |
| `source_links` | Home and Search, Handover Service (linked SharePoint places), Team Knowledge Service (its `TeamWorkspaces`: links offered for Team Knowledge mode) |
| `ensure_active` | Ordin Host (before a task, crew run or conversation starts) |
| `add_link` | Handover Service (`accept_and_start`, `start_workspace_for_stage`: result and place links), Team Knowledge Service (a new `GitRemote` link chosen in **Share knowledge with a team…**, SA-TEAM-01) |
| `revoke_grantee` | Package Catalogue (agent instance removed) |
| `working_copy_entry`, `set_working_copy_state`, `subscribe_working_copy_changes` | program, implementing the Push Service's `WorkingCopyStore` (R12) |
| `origin_version`, `subscribe_origin_changes` | Knowledge Service |
| `email_links`, `email_link`, `email_grant`, `email_grants`, `set_email_grant`, `active_workspaces_with_email` | Mail Service |
| `telegram_grant`, `telegram_grants` | Telegram Service |
| `slack_grant`, `slack_grants` | Slack Service |
| `opened` | Handover Service, Team Knowledge Service (check of a bound folder) |
| `deleted` | program (calls `OrdinHost::workspace_removed`), Team Knowledge Service (drops the binding and its clone) |
| `links_removed` | Team Knowledge Service (turns Team Knowledge mode off when its link is removed) |
| `summary` | Ordin Host (X-7) |
| `linked_repositories` | Ordin Host (X-7), Handover Service (Git places of a draft) |
| `save_to_inbox`, `save_generated` | Channel Gateway (chat files, step E; blocks without a text form, step H) |
| `origin_changes_since` | Home and Search (copy updates in *Since you last looked*) |

### Example

```rust
let ws = workspaces.create("Q3 supplier review".into()).await?;
// Workspace { id: 0192a0f1-1111-7222-8333-444455556666, name: "Q3 supplier review",
//   own_folder_place_id: 0192a0f1-…, state: Active, last_seen_at: None, moved_to_bin_at: None,
//   created_at: 2026-01-10T09:00:12.004Z }   (folder ~/Documents/ordin/Q3 supplier review created)

let link = workspaces.add_link(ws.id, LinkLocation::Sharepoint { location: contracts }, None).await?;
// SourceLink { kind: SharepointLocation, origin_location: "graph:drives/b!x9Fq…/items/01ABCDEF2GHIJ",
//   display_name: "Contracts", place_id: Some(<working-copy place>), state: Active, last_read_at: None, .. }
// background: LinkProgress { listed: 212, read: 212, not_read: 0, done: true }

workspaces.set_grant(ws.id, Grantee::AgentInstance { agent_instance_id: analyst }, link.place_id.unwrap(),
                     Some(FolderAccess::Read)).await?;
// FolderGrant { access: Read, .. }; the File Service hands it to the Agent Folder Manager and the Rules Engine.
```

## Internal Logic

### 1. Start

1. Load workspaces not in the Bin. For each: `files.publish_grants(id, grants(id))`; failures are retried with backoff 1 s, 2 s, 4 s, then logged `grants_publish_failed {workspace_id}` and retried at the next timer tick; until it succeeds the Rules Engine has no grants for that workspace, which denies (fails closed).
2. Watch every place of active and archived workspaces (`files.watch`). Places only of workspaces in the Bin are not watched.
3. For each active remote link without adapter tracking state, call `track_link`. Then run the origin check (step 7) for every active workspace, `CHECK_CONCURRENCY` links at a time, in the background.
4. Subscribe to `files.subscribe_changes()` (step 6.2, step 8.4). Journal events reach this service through its `EventSink` (step 8.3), registered by the program. Start the `CHECK_INTERVAL` timer.

Throughout, "Journal `k {fields}`" means `journal.append_entry(NewJournalEntry { kind: "k", component: "workspaces", run_id: None, crew_run_id: None, workspace_id: Some(<the workspace>), summary: <one plain sentence naming the action, no names or paths>, data: {fields} })`. A failed append is logged `journal_entry_failed {kind}` and does not undo the change.

### 2. Creating and changing workspaces

1. `create(name)`: trim; validate 1–80 (`WS_NAME_EMPTY`, `WS_NAME_TOO_LONG`); unique among `state != in_bin` (`WS_NAME_DUPLICATE`), compared case-insensitively *(assumed here)*.
2. Own folder (1D 2C-pass item 8 reading: the own folder stays, for loose files saved by the application — email attachments 02:399, Telegram files — not for dropped files, which are linked where they are, ADR-029): path `OWN_FOLDER_ROOT/<name>`, with characters `/ \ : * ? " < > |` replaced by `-`; if the folder exists and is not empty, append " (2)", " (3)" … ; create it; `rules.is_protected_location` must be false; `files.add_place(kind = workspace_folder)`. Failure → `WS_OWN_FOLDER_FAILED` (retryable) and no workspace row is written.
3. Insert the workspace (`state = active`) and its own-folder membership in `workspace_places` in one transaction. Journal `workspace_created {workspace_id}`.
4. `rename`: validate as step 2.1 excluding itself. The own folder is not renamed on disk (*assumed here*: the person may have opened it elsewhere). Journal `workspace_renamed`.
5. `archive` (active → archived), `restore` (archived → active): any other source state → `WS_STATE_INVALID`. Grants stay published while archived (*assumed here*: archived work can still be read by its agents when the person runs something there after restoring; no run starts while archived because `ensure_active` refuses).
6. `move_to_bin` (active or archived → in_bin): set `moved_to_bin_at`; `files.publish_grants(id, [])` so no agent reaches its places; unwatch places used by no other non-bin workspace; stop its timers. Journal `workspace_moved_to_bin`. Undo is `restore_from_bin`.
7. `restore_from_bin` (in_bin → active): name must still be unique among non-bin workspaces (else `WS_NAME_DUPLICATE`; the person renames first); clear `moved_to_bin_at`; republish grants; watch places; run the origin check.
8. `delete_from_bin(id)` (state must be `in_bin`): for each remote link, the adapter's `untrack_link(link.id)` and remove its working-copy place (`files.remove_place`) and delete `WORKING_COPY_ROOT/<link>` (ordin's own copy, not the person's documents; its unsent changes were named in `bin_impact` before the person confirmed); for each Confluence link `forget_link`; for each place membership, delete it and call `files.remove_place` when no other workspace holds the place (the folder on disk is untouched, 04:57); delete the workspace's grants, links, items, email links and email grants, then the workspace row, in one transaction after the external calls; then `journal.forget_workspace(id)` (its reports and dashboards; a failure is logged `workspace_forget_failed {workspace_id}` and retried at the next start for workspace ids journalled `workspace_deleted` without a `workspace_forgotten` entry). Journal `workspace_deleted`, and `workspace_forgotten` once `forget_workspace` succeeds; send the id on `deleted()`. `empty_bin` repeats this for every workspace in the Bin and returns the count.
9. `bin_impact`: count working-copy items in `changed`, `awaiting_push` or `origin_changed`, plus `files.held_edits` over its places; up to 10 display names.
10. `ensure_active`: not found → `WS_NOT_FOUND`; state not `active` → `WS_NOT_ACTIVE { state }`.
11. `Workspace.last_seen_at` is always returned `None` by this service (B7 contract D-9; Home and Search fills it).

### 3. Adding a link

1. `propose_link(id, location, display_name)`: workspace must be active. By kind:
   - `LocalFolder` / `GitRepositoryFolder`: with `on_server = true` → `WS_LOCAL_FOLDER_ON_SERVER` (the server's file system is not the person's computer; ServiceApi.md:564). Otherwise canonicalise the path; `rules.is_protected_location(&path)` true → `WS_PLACE_REFUSED` before any place is added; `GitRepositoryFolder` requires `<path>/.git` to exist (folder or file), else `WS_NOT_A_REPOSITORY`; `files.add_place(kind = persons_folder)` (an existing place is reused); a `FileError` for a protected or unreadable folder → `WS_PLACE_REFUSED { cause }` (words: "This folder belongs to the system and can't be added.", 11 §5.6); `origin_location` = the canonical path; `place_id` = the place.
   - `Sharepoint`: `origin_location = SharePointAdapter::origin_location(loc)`; `place_id` is set at confirmation (step 3.2).
   - `Confluence`: as SharePoint with the Confluence form; with `confluence = None` (personal server) → `WS_CONFLUENCE_UNAVAILABLE`.
   - `GitRemote` (SA-CLOSE-03; allowed on the server too): `url` must parse as `https://<host>/<owner>/<name>(.git)?` or `git@<host>:<owner>/<name>(.git)?`, `branch` 1–255 characters without control characters, `path` relative without `..` and ≤ 1,024 bytes, else `WS_GIT_REMOTE_INVALID`; `origin_location` = `git:<url with .git removed>#<branch>:<path>`; `place_id` stays `None`; `display_name` defaults to `<name>/<path>` or `<name>`.
   `display_name` defaults to the folder name, the location's path tail or the page title, 1–120 chars. Insert `state = proposed`; a duplicate `(workspace_id, kind, origin_location)` → `SRC_DUPLICATE`. Journal `source_link_proposed`.
2. `confirm_link(link)`: state must be `proposed` (else `WS_LINK_STATE_INVALID`). Local and git: insert `workspace_places` for the place (if absent), `files.watch([place])`. Remote: create `WORKING_COPY_ROOT/<link id>/`, `files.add_place(kind = working_copy, friendly_name = display_name)`, set `place_id`, insert `workspace_places`, `track_link`, then spawn the background read (step 4). Set `state = active`. Journal `source_link_added {kind}` (the Project Service opens a git repository folder as a project when it sees this entry's kind — Interaction).
   A `GitRemote` link at confirmation: `state = active` only (no place, `files.watch`, `track_link` or read). It is never checked by step 7, never granted (step 8.1 finds no place) and `remove_link` deletes only its row.
3. `add_link` = `propose_link` then `confirm_link`. When `confirm_link` fails, the proposed row of a SharePoint or Confluence link is deleted again, so no link remains (Gherkin *SharePoint needs a sign-in*); the proposed row of every other kind, a Jira link included, stays `proposed` so that the person can connect Jira and confirm it (Gherkin *Jira not connected*). **WS-ADD-1** *(amended January 2026)*: before proposing, `add_link` looks for a `proposed` link of this workspace with the same kind and origin (`prepare`'s); when there is one it calls `confirm_link` on it and returns its result, so adding the same issue again after connecting Jira confirms the waiting link instead of answering `SRC_DUPLICATE`. Local folders and repository folders are not looked up (they are confirmed at once). *(Found in the Phase 5 walk on Windows: after connecting Jira, adding the issue again was refused "That's already linked", and no screen confirms a proposed link.)*

```gherkin
  Scenario: Edge case — adding again after connecting Jira confirms the waiting link (WS-ADD-1)
    Given adding PROC-12 failed because Jira was not connected, so its link is proposed
    When the person connects Jira and adds PROC-12 again
    Then that link becomes active and the workspace has one link for it
```

4. `decline_link`: `proposed` only; delete the row (and, for local folders, nothing else: the place row is kept for other uses or removed by `remove_place` when no workspace holds it).
5. Adapter errors map, on `code()`, to: `*_SIGN_IN_NEEDED` → `WS_SOURCE_SIGN_IN_NEEDED` ("Sign in to SharePoint so Ordin can read the supplier folder.", 11 §5.13); `*_NOT_CONFIGURED` → `WS_SOURCE_NOT_CONFIGURED`; `*_ACCESS_DENIED` → `WS_SOURCE_ACCESS_DENIED` (the conversation offers "Ask the owner for access", 03:442 error posture); `*_NOT_FOUND` → `WS_SOURCE_NOT_FOUND`; `*_UNAVAILABLE`, `*_THROTTLED` → `WS_SOURCE_UNAVAILABLE` (retryable). On a failure during `confirm_link` the link stays `proposed` and nothing is half-added (the working-copy place is removed again).

### 4. Reading a remote link into the working copy (ADR-029; 03:442)

1. Walk the location with `list_children` breadth-first, stopping at `LINK_MAX_ITEMS` and 20 levels; progress `listed` counts files.
2. For each file in walk order, while the link's read bytes stay within `LINK_READ_BUDGET`: `fetch(item)` (`FETCH_CONCURRENCY` at a time) → `files.store_fetched(place, path, bytes, version.changed_by, version.changed_at)` → upsert `working_copy_items { origin_path, origin_version_read: version.tag, local_version: 1, state: read, read_at: now }` (insert only when absent; an existing item follows step 6). A file above the adapter's size limit, or beyond the budget, counts `not_read` and is kept in `working_copy_unread(link, origin_path, size)`; `read_item` reads one on first use. Each item read records its byte size in `working_copy_items.size_bytes`; the retry at each origin check (4.3) reads an unread row only when the link's recorded bytes plus the row's size stay within `LINK_READ_BUDGET`, so an item skipped for the budget stays unread until first use.
3. Per-item failures are logged `link_item_read_failed {source_link_id, code}` and the item is retried at the next origin check; the walk continues.
4. When done: `last_read_at = now`; journal `source_link_read {source_link_id, read, not_read}`. The walk runs once per link at confirmation and again after a 410/resync reported by the adapter; later changes arrive through step 7.

### 5. Removing a link

1. `remove_link` (the confirmation is the screens', 11 §5.6): state `active` (proposed → use `decline_link`).
2. Remove the grants on its place in this workspace and republish the workspace's grants.
3. Local and git: delete the `workspace_places` row; when no other workspace holds the place, `files.unwatch` and `files.remove_place`. The folder is untouched.
4. Remote: `untrack_link`, `files.remove_place(working-copy place)`, delete `WORKING_COPY_ROOT/<link>`, delete its items. Unsent changes in that working copy are lost with it; the screens' confirmation names them using `bin_impact`-style counts per link (*assumed here*: the HLD's removal confirmation for links says "Your documents stay where they are", which holds for the origin).
5. Delete the link row. Journal `source_link_removed {kind}`.
6. After the transaction, send `(workspace_id, link_id)` on `links_removed()` (amended January 2026, ADR-103); a send with no receiver is not an error.

### 6. Working-copy item states

1. `set_working_copy_state(id, state, origin_version)` validates the 2C transition table plus the two additions of step 6.3; else `WS_WORKING_COPY_TRANSITION_INVALID`. `origin_version` is required for `pushed` (the new origin version, stored in `origin_version_read`) and ignored otherwise. Callers: the Push Service (`changed → awaiting_push`, `awaiting_push → pushed`, `awaiting_push → origin_changed`, and back to `changed` when a push is rejected).
2. File Service changes on a working-copy place (`PlaceChange` Modified or Created for a path that has an item): `read → changed` whether the change was an agent's (`by_ordin = true`) or the person's held edit (ADR-048: "A saved edit is held … like a change by Ordin"); `local_version += 1`; send the item id on `subscribe_working_copy_changes` (the Push Service holds a waiting push on it, ADR-035). Removed → the item stays and the Push Service treats it as a local deletion it does not send (*assumed here*: deleting a remote document is outside ADR-029's pushes).
3. Transitions HLD 04:85 adds in revision 0.49.0, carried by 2C's table as amended (SA-CLOSE-01): `rejected` push → the Push Service sets `awaiting_push → changed` (changes kept locally, 04 PendingPush *rejected*; PushService.md does the same); a local change to a `pushed` item first applies `pushed → read` (the working copy equals the origin after a push) and then `read → changed`.
4. Origin changes (step 7): every `OriginChange` stores `origin_changed_by` and `origin_changed_at` on the item and is sent on `subscribe_origin_changes` as `OriginChanged`. Item `read` → re-fetch, `store_fetched`, new `origin_version_read`, stays `read`; `pushed` → re-fetch, `pushed → read`; `awaiting_push` → `origin_changed` (the Push Service stops the push, ADR-029); `changed` → unchanged (the Push Service checks the origin version before it proposes a push, 03:523); `origin_changed` → unchanged; removed at the origin → the item is kept with state unchanged and the origin change is reported to Home through the adapter.
5. `working_copy_entry(id)`: unknown id → `WS_WORKING_COPY_ITEM_NOT_FOUND`; join the item to its link (`kind`, `origin_location`, `display_name`, `place_id`, `workspace_id`); `relative_path` is the item's `origin_path` relative to the link root (the path `store_fetched` wrote, or the path in the local or git folder); for a git link, `git_branch` from the item row and `repository` from step 10.2.
6. `origin_version(workspace_id, link_kind, origin_path)`: `link_kind` other than `sharepoint_location` or `confluence_location` → `Invalid("SRC_KIND_MISMATCH")`; find the item of an active link of that kind in the workspace; return `OriginVersion { version: origin_version_read, changed_by: origin_changed_by, changed_at: origin_changed_at }`, or `None`. No adapter call is made: the value is at most `CHECK_INTERVAL` old while ordin runs (step 7).
7. Local and git folder items (ruling R12; the folder is its own working copy, nothing is fetched). A `PlaceChange` Created or Modified with `by_ordin = true` on the place of an active `local_folder` or `git_repository_folder` link, for a path with no item, inserts an item: `origin_path` = the path; `state = changed`, `local_version = 2`, `read_at = now`; `origin_version_read` = for a local folder `fver:<n>` where `n` is the version before the change (`PlaceChange.version − 1`, or `fver:0` when the file is new), for a git folder the commit of `refs/remotes/origin/<branch>` read as text from `<path>/.git` (`refs/remotes/origin/<branch>`, else the line of `packed-refs` naming it), with `git_branch` = the branch named by `.git/HEAD` (*chosen here*: no git library in this crate; a detached `HEAD` or an unreadable ref records no item and logs `working_copy_git_unreadable {source_link_id}`). The id is sent on `subscribe_working_copy_changes`. A change with `by_ordin = false` records nothing (the person's own edit of their own folder is not Ordin's change to send back); a later change to a path with an item follows step 6.2. These items take no part in origin checks (step 7): the Push Service checks the remote branch itself (git) or needs no check (local folder).

### 7. Origin checks (A-25; B7 contract D-8)

1. Triggers: `open(id)` (that workspace's links, awaited up to 10 s, then continued in the background; `open` also sends the id on `opened()`), start (every active workspace), and every `CHECK_INTERVAL` (every active workspace). A link already being checked is skipped.
2. For each active remote link: `check_changes(link)`; apply each `OriginChange` to its item (step 6.4); count it for `OpenReport.origin_changes`. A failing link is added to `checks_failed`, logged `origin_check_failed {source_link_id, code}`, and retried at the next trigger; a sign-in error stops further checks of that adapter until the next trigger.
3. For each active Confluence link of the workspace (folder publishing), call `confluence.sync_linked_folder(link, place)`; its report is journalled by the adapter.
4. Journal `origin_check_done {workspace_id, changes, failed}` per workspace per trigger.

### 8. Grants, Confluence links, approvals and linked-folder changes

1. `set_grant`: workspace not in the Bin; the place must be a member (`GRANT_PLACE_NOT_IN_WORKSPACE`); `access = None` deletes the grant; `Some(a)` inserts or updates (the unique key makes a repeat an update, never `GRANT_DUPLICATE` towards the caller); `kind = agent_folder` or `coding_task_worktree` places cannot be granted here (`WS_PLACE_REFUSED { cause: "hidden_place" }`; a worktree is granted to its session by the caller that starts the coding task, the Session Supervisor or the Crew Orchestrator, as the Project Service states — reconciliation row 662). Then `files.publish_grants(id, grants(id))`; failure → `WS_GRANT_PUBLISH_FAILED` (retryable) and the stored grant is rolled back, so stored and enforced grants never differ. Journal `grant_set {workspace_id, place_id, grantee_kind, access}`.
2. `propose_confluence_link`: workspace active; place a member; `folder` relative to the place (no `..`); resolve `audience` from `confluence.audience(location)` (`line`); insert `ConfluenceLink { state: proposed }`; `confluence.request_link_approval(link, place, workspace)` → store `approval_id`. On an approval error the row is deleted and the error returned (`WS_CONFLUENCE_UNAVAILABLE`).
3. Approval decisions (`EventSink::deliver`): an event whose `EventKind::parse(&event.kind)` is `Some(EventKind::ApprovalDecided)` has `event.data` decoded as `{ approval_id, state, decided_on }` (a body that does not decode is logged `approval_event_invalid {seq}` and skipped); other kinds are ignored. `lagged(next_seq)` re-reads with `journal.events_since(next_seq - 1, 1000)` until it reaches `Journal::last_seq` and applies each event as `deliver` does. On a decision matching a proposed link's `approval_id`: `approved` → `state = active`, `approved_at = now` (`CFL_NOT_APPROVED` guards the fields), then `sync_linked_folder`; `rejected` or `expired` → delete the proposed row (*assumed here*: 2C's table has no rejected state; **Not now** leaves nothing linked). Journal `confluence_link_decided {confluence_link_id, state}`.
4. Linked-folder changes: a `PlaceChange` under an active Confluence link's folder schedules `sync_linked_folder` after `LINKED_FOLDER_DEBOUNCE`; at most one sync per link runs at a time.
5. `pause` (active → paused), `resume` (paused → active, then sync), `remove` (active or paused → row deleted; `confluence.forget_link`; no Confluence page is deleted, 04:120).
6. `revoke_grantee(grantee)`: delete its folder grants and, for an agent instance, its email, Telegram and Slack grants in every workspace; republish each affected workspace's grants.

### 9. Email links and grants (ADR-070)

1. `propose_email_link`: validate the 2C rules; addresses lower-cased and deduplicated; insert `state = proposed`; `confirm_email_link` → `active`; `remove_email_link` deletes (the confirmation is the screens'). Journal `email_link_added` / `email_link_removed` with the kind only (no addresses in the journal entry).
2. Check state (`last_checked_at`, `new_since_last_looked`, `imap_folders`) is the Mail Service's, kept in its own table (2C C-26); this service neither stores nor writes it and returns the empty values on every `EmailLink` it reads.
3. `set_email_grant`: `None` deletes; `Some(access)` upserts. Journal `email_grant_set {workspace_id, access}`. `email_grant(id, agent)` reads the one row by its unique key.
4. `email_link(link)`: the row or `None`. `active_workspaces_with_email()`: distinct `workspace_id` of `email_links` with `state = 'active'` joined to workspaces with `state = 'active'`.

### 10. Telegram and Slack grants, and linked repositories

1. `set_telegram_grant(id, agent, access)`: workspace not in the Bin (`WS_NOT_ACTIVE`); `None` deletes; `Some(access)` upserts on `(workspace_id, agent_instance_id)`. Journal `telegram_grant_set {workspace_id, access}`. `telegram_grant` reads one row by that key; `telegram_grants` lists the workspace's rows.
1a. `set_slack_grant(id, agent, access)`: workspace not in the Bin (`WS_NOT_ACTIVE`); unknown workspace (`WS_NOT_FOUND`); `None` deletes; `Some(access)` upserts on `(workspace_id, agent_instance_id)`, keeping `id` and setting `granted_at = now` on each change. Journal `slack_grant_set {workspace_id, access}` (`access` is `null` for a removal; no agent name). `slack_grant` reads one row by that key; `slack_grants` lists the workspace's rows ordered by `granted_at`.
2. `linked_repositories(id)`: for each active `git_repository_folder` link, read `<place path>/.git/config` as text (a `.git` file pointing to a git directory is followed once) and take `url` of `[remote "origin"]`. Parse `https://<host>/<owner>/<name>(.git)?` or `git@<host>:<owner>/<name>(.git)?`; host `github.com` → `ShareHost::Github`; host `gitlab.com` or a host name starting with `gitlab.` → `ShareHost::Gitlab` *(assumed here)*; any other host, no origin remote, or an unreadable file → the link is left out and logged `repository_remote_unknown {source_link_id}`.
3. `summary(id)`: the workspace row, the friendly names of its places and the display names of its active links (own folder first, then links by `added_at`), and `linked_repositories(id)`.

### 10a. Saved chat files and origin changes since a time (SA-CLOSE-02)

1. `save_to_inbox(ws, name, bytes, origin)`: workspace not in the Bin (`WS_NOT_ACTIVE`); `name` trimmed, 1–255 characters, no `/`, `\`, `:`, control characters, and not `.` or `..` (`WS_FILE_NAME_INVALID`); `bytes.len()` ≤ `SAVED_FILE_MAX_BYTES` (`WS_FILE_TOO_LARGE`). Path `Inbox/<name>`; when it exists, `Inbox/<stem> (2).<ext>`, `(3)` … up to `(99)`, then `WS_FILE_NAME_INVALID`. `files.write_version(WriteVersion { place_id: own_folder_place_id, path, bytes, origin: FileVersionOrigin::Person, expected_hash: None })` (a chat file is the person's); a `FileError` → `WS_FILES_FAILED` (retryable as the File Service says). Return `PlaceFileRef { place_id, relative_path: path, display_path: "<workspace name> › Inbox › <saved name>" }`. Journal `inbox_file_saved {workspace_id, channel}` (no file name); `workspace_changed` (step 11).
2. `save_generated(ws, name, bytes, by)`: as step 1 with folder `Results/` and `origin: FileVersionOrigin::Run { run_id: by, tool: "channel_gateway" }`; display path "<workspace name> › Results › <saved name>". Journal `generated_file_saved {workspace_id, run_id}`.
3. `origin_changes_since(since)`: `working_copy_items` with `origin_changed_at > since`, joined to active links of non-bin workspaces, ordered by `origin_changed_at` descending, at most 1,000; each row becomes `OriginChanged { workspace_id, source_link_id, link_kind, origin_path, version: OriginVersion { version: origin_version_read, changed_by: origin_changed_by, changed_at: origin_changed_at }, removed: false }`. A datastore error → `WS_DATASTORE_UNAVAILABLE`.

### 11. `workspace_changed` events

1. After each committed change the tree shows — `create`, `rename`, `archive`, `restore`, `move_to_bin`, `restore_from_bin`, `delete_from_bin`, `confirm_link`, `add_link`, `remove_link`, `set_grant`, `revoke_grantee`, a Confluence link's proposal, decision, pause, resume or removal, an email link's confirmation or removal, `set_email_grant`, `set_telegram_grant`, `set_slack_grant`, and the end of a background link read — append `journal.append_event(EventKind::WorkspaceChanged.as_str(), json!({"workspace_id": id}))` once per affected workspace. A failed append is logged `workspace_event_failed {workspace_id}` and does not undo the change (the screens reload on their next open).

## Data Model

SQLite (desktop, personal server), in the Journal's `Datastore` (D4). This module does not run in the agent profile, so `migrations()` has an empty `postgres` slice; the SQL below is migration step 1 of module `workspaces`.

```sql
CREATE TABLE workspaces (
    id                   TEXT PRIMARY KEY,
    name                 TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 80),
    name_key             TEXT NOT NULL,                  -- lower(trim(name)) for the uniqueness rule
    own_folder_place_id  TEXT NOT NULL,
    state                TEXT NOT NULL CHECK (state IN ('active','archived','in_bin')),
    moved_to_bin_at      TEXT,
    created_at           TEXT NOT NULL,
    CHECK ((state = 'in_bin') = (moved_to_bin_at IS NOT NULL))
);
CREATE UNIQUE INDEX workspaces_name_not_in_bin ON workspaces (name_key) WHERE state != 'in_bin';

CREATE TABLE workspace_places (
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    place_id      TEXT NOT NULL,
    added_at      TEXT NOT NULL,
    PRIMARY KEY (workspace_id, place_id)
);
CREATE INDEX workspace_places_place ON workspace_places (place_id);

CREATE TABLE folder_grants (
    id            TEXT PRIMARY KEY,
    workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    grantee       TEXT NOT NULL,                         -- JSON Grantee
    grantee_key   TEXT NOT NULL,                         -- 'agent:<id>' or 'crew:<id>'
    place_id      TEXT NOT NULL,
    access        TEXT NOT NULL CHECK (access IN ('read','read_and_change')),
    granted_at    TEXT NOT NULL,
    UNIQUE (workspace_id, grantee_key, place_id),
    FOREIGN KEY (workspace_id, place_id) REFERENCES workspace_places(workspace_id, place_id) ON DELETE CASCADE
);
CREATE INDEX folder_grants_grantee ON folder_grants (grantee_key);

CREATE TABLE source_links (
    id               TEXT PRIMARY KEY,
    workspace_id     TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    kind             TEXT NOT NULL CHECK (kind IN ('local_folder','git_repository_folder','sharepoint_location','confluence_location','git_remote')),
    origin_location  TEXT NOT NULL CHECK (length(origin_location) BETWEEN 1 AND 2048),
    display_name     TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
    place_id         TEXT,
    state            TEXT NOT NULL CHECK (state IN ('proposed','active')),
    added_at         TEXT NOT NULL,
    last_read_at     TEXT,
    UNIQUE (workspace_id, kind, origin_location)
);

CREATE TABLE working_copy_items (
    id                   TEXT PRIMARY KEY,
    source_link_id       TEXT NOT NULL REFERENCES source_links(id) ON DELETE CASCADE,
    origin_path          TEXT NOT NULL CHECK (length(origin_path) BETWEEN 1 AND 2048),
    origin_version_read  TEXT NOT NULL CHECK (length(origin_version_read) BETWEEN 1 AND 256),
    local_version        INTEGER NOT NULL CHECK (local_version >= 1),
    state                TEXT NOT NULL CHECK (state IN ('read','changed','awaiting_push','pushed','origin_changed')),
    read_at              TEXT NOT NULL,
    origin_changed_by    TEXT,                            -- from the adapter's OriginChange
    git_branch           TEXT,                            -- git folder links only (Internal Logic 6.7)
    origin_changed_at    TEXT,
    size_bytes           INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0), -- bytes read; the retry's budget sum
    UNIQUE (source_link_id, origin_path)
);
CREATE INDEX working_copy_items_origin_changed ON working_copy_items (origin_changed_at);

CREATE TABLE working_copy_unread (
    source_link_id  TEXT NOT NULL REFERENCES source_links(id) ON DELETE CASCADE,
    origin_path     TEXT NOT NULL,
    item_ref        TEXT NOT NULL,                        -- JSON SharePointItemRef or RemoteItemRef of the adapter
    size_bytes      INTEGER NOT NULL,
    PRIMARY KEY (source_link_id, origin_path)
);

CREATE TABLE confluence_links (
    id                TEXT PRIMARY KEY,
    workspace_id      TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    place_id          TEXT NOT NULL,
    folder            TEXT NOT NULL,
    confluence_space  TEXT NOT NULL CHECK (length(confluence_space) BETWEEN 1 AND 255),
    parent_page_id    TEXT NOT NULL CHECK (length(parent_page_id) BETWEEN 1 AND 64 AND parent_page_id GLOB '[0-9]*'),
    audience          TEXT NOT NULL CHECK (length(audience) BETWEEN 1 AND 500),
    approval_id       TEXT,
    approved_at       TEXT,
    state             TEXT NOT NULL CHECK (state IN ('proposed','active','paused')),
    CHECK (state = 'proposed' OR (approval_id IS NOT NULL AND approved_at IS NOT NULL))
);
CREATE INDEX confluence_links_approval ON confluence_links (approval_id);

CREATE TABLE email_links (
    id                     TEXT PRIMARY KEY,
    workspace_id           TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    kind                   TEXT NOT NULL CHECK (kind IN ('folder_or_label','people_and_domains')),
    folder_or_label        TEXT,
    addresses              TEXT NOT NULL,                -- JSON array
    domains                TEXT NOT NULL,                -- JSON array
    display_name           TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
    state                  TEXT NOT NULL CHECK (state IN ('proposed','active')),
    added_at               TEXT NOT NULL
    -- no check columns: the Mail Service keeps them in mail_link_check_state (2C C-26)
);

CREATE TABLE email_grants (
    id                 TEXT PRIMARY KEY,
    workspace_id       TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    agent_instance_id  TEXT NOT NULL,
    access             TEXT NOT NULL CHECK (access IN ('read_email','read_and_draft_email')),
    granted_at         TEXT NOT NULL,
    UNIQUE (workspace_id, agent_instance_id)
);

CREATE TABLE telegram_grants (
    id                 TEXT PRIMARY KEY,
    workspace_id       TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    agent_instance_id  TEXT NOT NULL,
    access             TEXT NOT NULL CHECK (access IN ('read_telegram','read_and_draft_telegram')),
    granted_at         TEXT NOT NULL,
    UNIQUE (workspace_id, agent_instance_id)
);
-- step (2, "slack grants", …)
CREATE TABLE slack_grants (
    id                 TEXT PRIMARY KEY,
    workspace_id       TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    agent_instance_id  TEXT NOT NULL,
    access             TEXT NOT NULL CHECK (access IN ('read_slack','read_and_draft_slack')),
    granted_at         TEXT NOT NULL,
    UNIQUE (workspace_id, agent_instance_id)
);
```

Rollback: the migration only creates tables (SA-XC-07 backup); step 2 (`slack_grants`, amended January 2026, ADR-102) only creates a table that no other row refers to. Deleting a workspace deletes only rows of this module and ordin's own working-copy folders under the application data root; no statement or step deletes a folder or file of the person's (04:57, 11 §5.13 "Removing a workspace never deletes documents").

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Saved file name empty, too long, with a path character, or no free numbered name | `Err(permanent)` | `WS_FILE_NAME_INVALID` | `{"error":"ordin couldn't save a file with that name.","code":"WS_FILE_NAME_INVALID","action":null}` |
| Saved file over 100 MiB | `Err(permanent)` | `WS_FILE_TOO_LARGE` | `{"error":"That file is too large to keep in the workspace.","code":"WS_FILE_TOO_LARGE","action":null}` |
| Git repository address, branch or path malformed | `Err(permanent)` | `WS_GIT_REMOTE_INVALID` | `{"error":"That repository address isn't one ordin can link.","code":"WS_GIT_REMOTE_INVALID","action":null}` |
| Workspace id unknown | `Err(permanent)` | `WS_NOT_FOUND` | `{"error":"That workspace is no longer in ordin.","code":"WS_NOT_FOUND","action":null}` |
| Work started in an archived or binned workspace | `Err(permanent)` | `WS_NOT_ACTIVE` | `{"error":"Restore this workspace before starting work in it.","code":"WS_NOT_ACTIVE","action":null}` |
| Name empty / longer than 80 / already used | `Err(permanent)` | `WS_NAME_EMPTY`, `WS_NAME_TOO_LONG`, `WS_NAME_DUPLICATE` | `{"error":"Another workspace already has that name.","code":"WS_NAME_DUPLICATE","action":null}` (one sentence per code) |
| Lifecycle change from a state that does not allow it | `Err(permanent)` | `WS_STATE_INVALID` | `{"error":"That can't be done to this workspace right now.","code":"WS_STATE_INVALID","action":null}` |
| Own folder cannot be created | `Err(retryable)` | `WS_OWN_FOLDER_FAILED` | `{"error":"ordin couldn't create the workspace's folder in Documents.","code":"WS_OWN_FOLDER_FAILED","action":"try_again"}` |
| Link id unknown | `Err(permanent)` | `WS_LINK_NOT_FOUND` | `{"error":"That location is no longer in this workspace.","code":"WS_LINK_NOT_FOUND","action":null}` |
| Link not in the state the call needs | `Err(permanent)` | `WS_LINK_STATE_INVALID` | — (internal; screens offer only valid actions) |
| Chosen folder is not a git repository | `Err(permanent)` | `WS_NOT_A_REPOSITORY` | `{"error":"This folder isn't a code repository.","code":"WS_NOT_A_REPOSITORY","action":null}` |
| Folder protected, unreadable, or a hidden place | `Err(permanent)` | `WS_PLACE_REFUSED` | `{"error":"This folder belongs to the system and can't be added.","code":"WS_PLACE_REFUSED","action":null}` |
| Location already linked | `Err(permanent)` | `SRC_DUPLICATE` | `{"error":"That location is already in this workspace.","code":"SRC_DUPLICATE","action":null}` |
| Location or name malformed | `Err(permanent)` | `SRC_LOCATION_INVALID`, `SRC_NAME_INVALID`, `SRC_PLACE_MISMATCH` | — (internal) |
| Origin needs a sign-in | `Err(permanent)` until sign-in | `WS_SOURCE_SIGN_IN_NEEDED` | `{"error":"Sign in to SharePoint so Ordin can read this location.","code":"WS_SOURCE_SIGN_IN_NEEDED","action":"sign_in_again"}` (Confluence: "Sign in to Confluence to see the pages linked to this workspace.") |
| Origin not set up by the company | `Err(permanent)` | `WS_SOURCE_NOT_CONFIGURED` | `{"error":"This place isn't set up for your company in ordin.","code":"WS_SOURCE_NOT_CONFIGURED"}` |
| No access at the origin | `Err(permanent)` | `WS_SOURCE_ACCESS_DENIED` | `{"error":"You don't have access to this location.","code":"WS_SOURCE_ACCESS_DENIED","action":null}` |
| Origin location gone | `Err(permanent)` | `WS_SOURCE_NOT_FOUND` | `{"error":"This location no longer exists where it lived.","code":"WS_SOURCE_NOT_FOUND","action":null}` |
| Origin unreachable or throttled | `Err(retryable)` | `WS_SOURCE_UNAVAILABLE` | `{"error":"Can't reach this location right now.","code":"WS_SOURCE_UNAVAILABLE","action":"try_again"}` |
| Confluence asked for on the personal server, or its approval could not be requested | `Err(permanent)` / `Err(retryable)` | `WS_CONFLUENCE_UNAVAILABLE` | `{"error":"Confluence isn't available here.","code":"WS_CONFLUENCE_UNAVAILABLE","action":null}` |
| `read_item` of a file above the adapter's limit | `Err(permanent)` | `WS_ITEM_TOO_LARGE` | `{"error":"This document is too large for ordin to read.","code":"WS_ITEM_TOO_LARGE","action":null}` |
| Working-copy state change not allowed | `Err(permanent)` (caller defect) | `WS_WORKING_COPY_TRANSITION_INVALID` | — (internal) |
| Grant on a place not in the workspace | `Err(permanent)` | `GRANT_PLACE_NOT_IN_WORKSPACE` | — (internal) |
| Grants could not be handed to enforcement | `Err(retryable)` | `WS_GRANT_PUBLISH_FAILED` | `{"error":"ordin couldn't update who can use this folder.","code":"WS_GRANT_PUBLISH_FAILED","action":"try_again"}` |
| Confluence link fields invalid | `Err(permanent)` | `CFL_SPACE_INVALID`, `CFL_PARENT_INVALID`, `CFL_AUDIENCE_INVALID`, `CFL_NOT_APPROVED` | — (internal) |
| Email link or grant invalid | `Err(permanent)` | `MAIL_LINK_FIELDS_MISMATCH`, `MAIL_ADDRESS_INVALID`, `MAIL_DOMAIN_INVALID`, `MAIL_IMAP_STATE_INVALID`, `MAIL_GRANT_DUPLICATE` | `{"error":"Check the addresses and try again.","code":"MAIL_ADDRESS_INVALID","action":null}` |
| File Service call failed | `Err(retryable)` | `WS_FILES_FAILED` | `{"error":"ordin couldn't update this workspace's documents.","code":"WS_FILES_FAILED","action":"try_again"}` |
| Local or git folder linked on the ordin server | `Err(permanent)` | `WS_LOCAL_FOLDER_ON_SERVER` | `{"error":"Folders on your computer can't be added to a workspace on the server.","code":"WS_LOCAL_FOLDER_ON_SERVER","action":null}` |
| Working-copy item id unknown | `Err(permanent)` | `WS_WORKING_COPY_ITEM_NOT_FOUND` | — (internal; caller defect) |
| `origin_version` asked for a local or git link kind | `Err(permanent)` | `SRC_KIND_MISMATCH` | — (internal; caller defect) |
| Own tables unreachable | `Err(retryable)` | `WS_DATASTORE_UNAVAILABLE` | `{"error":"ordin couldn't reach its own records.","code":"WS_DATASTORE_UNAVAILABLE","action":"try_again"}` |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Workspace Service

  Scenario: Happy path — create a workspace with its own folder
    When create("Q3 supplier review") is called
    Then a workspace in state active is returned
    And the folder "~/Documents/ordin/Q3 supplier review" exists and is a workspace_folder place in it

  Scenario: Error path — duplicate name among workspaces not in the Bin
    Given a workspace "Q3 supplier review" exists
    When create("q3 supplier review") is called
    Then it fails with WS_NAME_DUPLICATE

  Scenario: Edge case — a binned workspace's name can be reused
    Given "Q3 supplier review" is in the Bin
    When create("Q3 supplier review") is called
    Then it succeeds
    And restore_from_bin of the binned one fails with WS_NAME_DUPLICATE

  Scenario: Happy path — add a SharePoint location and read it
    Given the SharePoint double lists 212 files under "Suppliers/Contracts"
    When add_link is called with that location
    Then the link is active with a working_copy place
    And after the background read link_progress shows read 212 and done true
    And 212 working-copy items are in state read with the cTag read as origin_version_read

  Scenario: Error path — SharePoint needs a sign-in
    Given the SharePoint Adapter returns SP_SIGN_IN_NEEDED
    When add_link is called with a SharePoint location
    Then it fails with WS_SOURCE_SIGN_IN_NEEDED and no link or working-copy place remains

  Scenario: Error path — a protected folder is refused
    When add_link is called with LocalFolder "/System"
    Then it fails with WS_PLACE_REFUSED

  Scenario: Error path — a folder without .git is not a repository
    When add_link is called with GitRepositoryFolder "/Users/asha/notes"
    Then it fails with WS_NOT_A_REPOSITORY

  Scenario: Happy path — a grant in one workspace gives nothing in another
    Given place P belongs to workspaces A and B
    When set_grant(A, analyst, P, Some(read)) is called
    Then the File Service receives grants for A containing the grant
    And grants(B) is empty

  Scenario: Edge case — "can't use" removes a grant
    Given analyst can read P in A
    When set_grant(A, analyst, P, None) is called
    Then grants(A) no longer holds it and the File Service receives A's grants without it

  Scenario: Error path — grant hand-off failure leaves the stored grant unchanged
    Given the File Service fails publish_grants
    When set_grant(A, analyst, P, Some(read_and_change)) is called
    Then it fails with WS_GRANT_PUBLISH_FAILED and grants(A) is as before

  Scenario: Happy path — an origin change refreshes an unchanged working copy
    Given item "Kestrel MSA.docx" is read at cTag c4
    And check_changes reports it at cTag c5 changed by "Sam Lee"
    When the workspace is opened
    Then the item is re-read, stays read, and its origin_version_read is c5

  Scenario: Error path — an origin change during a pending push holds it
    Given item "Kestrel MSA.docx" is awaiting_push
    When check_changes reports a new cTag for it
    Then its state becomes origin_changed

  Scenario: Edge case — an agent's edit marks the item changed
    Given item "Pricing.pptx" is read
    When the File Service reports Modified by_ordin true for its path
    Then its state is changed and local_version is 2

  Scenario: Happy path — moving to the Bin withdraws agents' access and keeps documents
    Given workspace A has grants and a local folder link
    When move_to_bin(A) is called
    Then the File Service receives an empty grant list for A
    And the local folder still exists on disk

  Scenario: Happy path — deleting from the Bin removes ordin's records only
    Given workspace A is in the Bin with a SharePoint link
    When delete_from_bin(A) is called
    Then A's rows are gone, its working-copy folder under the application data root is deleted
    And the person's own folder "~/Documents/ordin/A" still exists

  Scenario: Happy path — a Confluence link becomes active on approval
    Given a proposed Confluence link with approval_id X
    When the event approval_decided with approval_id X and state approved arrives
    Then the link is active with approved_at set and sync_linked_folder is called

  Scenario: Edge case — Not now on the link card leaves nothing linked
    When the event approval_decided with approval_id X and state rejected arrives
    Then the proposed Confluence link row is deleted

  Scenario: Error path — work cannot start in an archived workspace
    Given workspace A is archived
    When ensure_active(A) is called
    Then it fails with WS_NOT_ACTIVE

  Scenario: Error path — a local folder cannot be linked on the server
    Given the service runs with on_server true
    When add_link is called with LocalFolder "/srv/data"
    Then it fails with WS_LOCAL_FOLDER_ON_SERVER and no place is added

  Scenario: Happy path — an origin change is broadcast and its version is readable
    Given item "Kestrel MSA.docx" of A's SharePoint link is read at cTag c4
    When check_changes reports it at cTag c5 changed by "Sam Lee"
    Then subscribe_origin_changes delivers OriginChanged for A with version c5 and changed_by "Sam Lee"
    And origin_version(A, sharepoint_location, "Kestrel MSA.docx") returns version c5

  Scenario: Happy path — an agent's edit to a working copy is announced to the Push Service's store
    Given item "Pricing.pptx" is read
    When the File Service reports Modified by_ordin true for its path
    Then subscribe_working_copy_changes delivers the item's id
    And working_copy_entry for it names the working-copy place and the path "Pricing.pptx"

  Scenario: Happy path — an agent's change in a git folder becomes a working-copy item
    Given A links the git folder "supplier-portal" on branch main whose refs/remotes/origin/main is c0ffee
    When the File Service reports Modified by_ordin true for "docs/rates.md"
    Then a working-copy item in state changed is recorded with origin_version_read c0ffee and git_branch main
    And subscribe_working_copy_changes delivers its id

  Scenario: Edge case — the person's own edit of a local folder records no item
    When the File Service reports Modified by_ordin false for a file in a local folder link
    Then no working-copy item is recorded

  Scenario: Happy path — a Telegram grant is recorded and then removed
    When set_telegram_grant(A, analyst, Some(read_telegram)) is called
    Then telegram_grant(A, analyst) returns access read_telegram
    And after set_telegram_grant(A, analyst, None) telegram_grant(A, analyst) returns None

  Scenario: Happy path — opening a workspace is announced
    When open(A) is called
    Then opened() delivers A

  Scenario: Happy path — a linked GitHub repository is summarised
    Given A links the git folder whose origin remote is "git@github.com:acme/pricing.git"
    When summary(A) is called
    Then repositories holds host github and repository "acme/pricing"

  Scenario: Edge case — a repository on another host is left out
    Given A links a git folder whose origin remote is on "git.example.net"
    When linked_repositories(A) is called
    Then the list is empty and repository_remote_unknown is logged

  Scenario: Happy path — a change the tree shows emits workspace_changed
    When rename(A, "Q3 suppliers") is called
    Then the Journal receives the event workspace_changed with workspace_id A

  Scenario: A chat file is saved in the workspace's Inbox
    Given workspace A "Q3 supplier review" already holds "Inbox/quote.pdf"
    When save_to_inbox(A, "quote.pdf", bytes, chat telegram) is called
    Then the File Service writes "Inbox/quote (2).pdf" in A's own folder with origin person
    And the result's display_path is "Q3 supplier review › Inbox › quote (2).pdf"

  Scenario: A file name with a path character is refused
    When save_generated(A, "../x.json", bytes, run R) is called
    Then it fails with WS_FILE_NAME_INVALID and nothing is written

  Scenario: Origin changes since a time
    Given a SharePoint item of A changed at its origin at 10:00 and another at 08:00
    When origin_changes_since(09:00) is called
    Then one OriginChanged is returned for the 10:00 item

  Scenario: A remote Git folder is linked without a clone
    When add_link(A, GitRemote { url: "https://github.com/acme/contracts", branch: "main", path: "handover" }) is called
    Then the link is active with kind git_remote and no place
    And no folder is created and no origin check runs for it
```

## Performance / Security / Observability

- **Performance targets.** `list`, `get`, `ensure_active`, `grants`, `source_links` ≤ 20 ms p95 at 200 workspaces (*chosen here*; within A-03's 150 ms); `create` ≤ 150 ms p95 (A-03); `open` returns within 150 ms p95 with checks continuing in the background, and its awaited origin checks are capped at 10 s; `set_grant` ≤ 100 ms p95 including the hand-off; a background read of 1,000 SharePoint files of 200 KiB median ≤ 5 minutes on the company network (*chosen here*, network-bound). Memory: at most `FETCH_CONCURRENCY` fetched items in memory per link.
- **Security.** Grants are scoped per workspace and handed to enforcement before the change is reported (stored and enforced never differ); a workspace in the Bin has no grants; protected locations are refused; dropped and picked paths come from the system picker or a drop event; Service API inputs are typed with unknown fields refused; email addresses and Confluence fields are validated as 2C states; approval decisions are matched by approval id the service stored, never by data from the event payload alone.
- **Never logged.** Workspace names, folder paths, display names, email addresses and domains, origin locations, file names. Logs carry ids and counts.
- **Observability (logs only; SA-XC-04/05).** `tracing` events with `component = "workspaces"`: `workspace_created|renamed|archived|restored|moved_to_bin|deleted {workspace_id}`, `source_link_proposed|added|removed {source_link_id, kind}`, `source_link_read {source_link_id, read, not_read, elapsed_ms}`, `link_item_read_failed {source_link_id, code}`, `origin_check_done {workspace_id, changes, failed}`, `origin_check_failed {source_link_id, code}`, `grant_set {workspace_id, place_id, grantee_kind, access}`, `grants_publish_failed {workspace_id}`, `confluence_link_decided {confluence_link_id, state}`, `workspace_forget_failed {workspace_id}`, `approval_event_invalid {seq}`, `journal_entry_failed {kind}`.

## Gaps

None.

---

## Amendment January 2026 — Slack for working together (ADR-102)

Slack grants are recorded here exactly as Telegram grants are (2C `TelegramGrant`, C-25): this service records them; the Slack Service enforces them.

The sections above carry the change in place: `SlackGrantId`, `SlackGrant`, `SlackAccess` (Shared Context); `set_slack_grant`, `slack_grants`, `slack_grant` and the Service API rows `workspaces.set_slack_grant`, `workspaces.slack_grants` (Public Interface); the Slack Service among the callers of `get`, `slack_grant` and `slack_grants`; §8 step 6 (removing a grantee deletes its Slack grants), §10 step 1a (`set_slack_grant`, journal `slack_grant_set`) and §11 step 1 (`workspace_changed`); and migration step 2, `(2, "slack grants", MIGRATION_2_SQL)` in the SQLite slice (the `postgres` slice stays empty: no agent profile), which creates `slack_grants`. Deleting a workspace cascades to its Slack grants as to its Telegram grants. No new error code: `set_slack_grant` refuses with the existing `WS_NOT_FOUND` and `WS_NOT_ACTIVE` rows.

### Acceptance Criteria (Gherkin) — added scenarios

```gherkin
  Scenario: Happy path — a Slack grant is recorded and then removed
    When set_slack_grant(A, analyst, Some(read_and_draft_slack)) is called
    Then slack_grant(A, analyst) returns access read_and_draft_slack
    And "slack_grant_set" is journalled with access read_and_draft_slack and workspace_changed is appended for A
    And after set_slack_grant(A, analyst, None) slack_grant(A, analyst) returns None

  Scenario: Edge case — a grant in one workspace gives nothing in another
    Given analyst has read_slack in workspace A
    Then slack_grant(B, analyst) returns None

  Scenario: Error path — a Slack grant in a binned workspace
    Given workspace A is in the Bin
    When set_slack_grant(A, analyst, Some(read_slack)) is called
    Then it fails with WS_NOT_ACTIVE and no row is written

  Scenario: Happy path — removing an agent removes its Slack grants
    Given analyst has Slack grants in workspaces A and B
    When revoke_grantee(analyst) is called
    Then slack_grants(A) and slack_grants(B) hold no row for analyst
```

### Gaps

None.

## Amendment January 2026 — Team knowledge (ADR-103)

> Source: decision 83 (the user's decisions D1–D10 of January 2026); HLD revision 0.51.0, ADR-103. Counterpart: `components/TeamKnowledgeService.md` (§A, §B and its `TeamWorkspaces` trait).

### Purpose (addition)

A workspace's `GitRemote` link may be the folder a workspace shares team knowledge through. This service still only records the link; the Team Knowledge Service owns the binding, its clone and every read and write of the folder.

### Approach (addition)

The Team Knowledge Service learns about link removal from a new broadcast, `links_removed()`, in the same shape as `opened()` and `deleted()`, so this service gains no edge to a later module and no knowledge of Team Knowledge mode. Rejected: *refusing `remove_link` while a workspace shares through the link* — the person removes links on the Add to this workspace screen and would meet a refusal with no way to act on it there; removing the link turns the mode off instead.

### Shared Context (additions)

N/A — no type is added; `SourceLinkId`, `WorkspaceId` and `LinkLocation::GitRemote` are those above.

### Public Interface (additions)

The sections above carry the change in place: `links_removed()` (Public Interface, *Workspace notices for later modules*) and the Team Knowledge Service among the callers of `get`, `source_links`, `add_link`, `opened`, `deleted` and `links_removed`. No Service API command is added.

**A second emitter of `workspace_changed`.** The Team Knowledge Service appends `workspace_changed { workspace_id }` through the Journal (`EventKind::WorkspaceChanged`, 2C wire) when a workspace's team knowledge status changes (turned on or off, something new to get, a get finished). The payload is the one of §11; the screens re-read `team_knowledge.status` on it as they re-read the tree. This service's own §11 rule is unchanged.

### Internal Logic (changes)

§5 step 6 (added in place): after a link row is deleted, send `(workspace_id, link_id)` on `links_removed()`.

### Data Model (additive migration)

N/A — no table or column changes.

### Error Table (rows added)

N/A — no new code; `remove_link` refuses exactly as above.

### Acceptance Criteria (Gherkin, added)

```gherkin
  Scenario: Happy path — removing a link is announced to later modules
    Given workspace A with an active GitRemote link L
    And a receiver subscribed to links_removed()
    When remove_link(L) is called
    Then the receiver gets (A, L) after the link row is gone
    And the Journal receives workspace_changed with workspace_id A
```

### Performance, Security, Observability (additions)

N/A — one broadcast send per removed link; nothing logged beyond `source_link_removed`.

### Gaps

None.

## Amendment January 2026 — Jira issues and handovers (ADR-106)

> Source: decision 86 (the user's decisions of January 2026: Jira as a handover place and Jira issues as workspace links); HLD revision 0.54.0, ADR-106. Counterparts: `components/JiraAdapter.md` (every call to Jira), `components/HandoverService.md` (amendment January 2026 — Jira issues and handovers: linking the issue on acceptance).

### Purpose (addition)

A workspace can link one or more **Jira issues**. A linked issue becomes read-only working-copy items: its summary and description, each comment, each attachment, and one list of its sub-tasks and linked issues. Ordin and the agents read them like any other linked item. When the issue changes in Jira, the item is shown as changed at its origin within one check interval and nothing local is overwritten until the person chooses **Bring in the new version** (11 §5.13). Removing the link removes the local copy only. This service never writes to Jira.

### Approach (addition)

The Jira Adapter owns every call to Jira and keeps no link state, so this service maps one issue to its items itself, from one `JiraAdapter::issue` read, and compares versions on each origin check. Rejected: *giving the Jira Adapter the seven reading methods the SharePoint and Confluence Adapters have* — an issue is one record with parts, not a folder tree, and a walk would cost a request per part where one read returns them all; *re-reading a changed item at once, as for SharePoint and Confluence* — the person must see that the issue changed before the copy Ordin quotes moves (decision 86, "nothing local is overwritten").

### Shared Context (additions)

The sections above carry these in place, each marked: `SourceLinkKind::JiraIssue` (stored `jira_issue`), `LinkLocation::JiraIssue { address }`, `WorkingCopyItem.origin_newer_at`, `WorkspaceDeps.jira`.

Jira Adapter items used here (provider text in `components/JiraAdapter.md` is authoritative):

```rust
// ordin-jira
impl JiraAdapter {
    pub fn parse_issue_address(address: &str) -> Result<JiraIssueRef, JiraError>;
    pub fn issue_address(issue: &JiraIssueRef) -> String;         // canonical form
    pub async fn issue(&self, issue: &JiraIssueRef) -> Result<JiraIssueContent, JiraError>;
    pub async fn download_attachment(&self, issue: &JiraIssueRef, attachment_id: &str,
                                     dest_path: &std::path::Path) -> Result<JiraDownload, JiraError>;
}
// JiraDownload { bytes_written: u64, sha256: Sha256Hex }; MAX_ATTACHMENT_BYTES 100 MiB (the adapter refuses above it with JIRA_TOO_LARGE).
// JiraIssueRef { site, key }; JiraIssueContent { summary: JiraIssueSummary, description_markdown, comments: Vec<JiraComment>,
// attachments: Vec<JiraAttachment>, subtasks: Vec<JiraIssueSummary>, linked: Vec<JiraLinkedIssue> };
// JiraIssueSummary { issue, id, summary, assignee: Option<JiraUser>, status_category, labels, updated };
// JiraComment { id, author: JiraUser, created, updated, body_markdown, code_blocks: Vec<JiraCodeBlock { language, text }> };
// JiraAttachment { id, filename, mime_type, size, created }; JiraLinkedIssue { relation, issue: JiraIssueSummary }.
// `JiraError` implements `CodedError`; this service reads `code()` (`JIRA_*`).
```

Constants (*chosen here* unless cited):

| Constant | Value |
|---|---|
| `JIRA_ATTACHMENT_MAX_BYTES` | 100 MiB per attachment, the Jira Adapter's `MAX_ATTACHMENT_BYTES`; a larger one is listed as not read, as step 4.2 does for any remote item above its adapter's limit |
| `JIRA_DOWNLOAD_DIR` | `<data_root>/tmp/jira/` — one file per download, named by a new UUIDv7, deleted after `store_fetched` whether it succeeded or not |
| Record-comment markers | a comment is a **handover record comment** when one of its `code_blocks` has a first line equal to `# ordin.handover/v1 event` or `# ordin.handover/v1 record` (HandoverService.md amendment January 2026 — Jira issues and handovers) |

### Public Interface (additions)

- `propose_link`, `add_link` and `confirm_link` accept `LinkLocation::JiraIssue { address }`; no new method. The Handover Service links the issue of an accepted Jira handover with `add_link(ws, LinkLocation::JiraIssue { address }, Some(display_name))`, the method it already calls for SharePoint and Git places.
- `read_item(link, origin_path)` also brings one Jira item up to date when its `origin_newer_at` is set (§J.4).
- `origin_version(workspace_id, link_kind, origin_path)` accepts `jira_issue` as `link_kind` (§J.4).
- Service API: no new command. `workspaces.add_link` carries the new `LinkLocation` variant; `workspaces.read_item` brings a Jira item up to date.

### Internal Logic (additions) — §J. Jira issue links

1. **Proposing.** `propose_link(id, LinkLocation::JiraIssue { address })`: with `jira = None` (personal server) → `WS_JIRA_UNAVAILABLE`. `JiraAdapter::parse_issue_address(address)`: `JIRA_ADDRESS_INVALID` → `WS_JIRA_ADDRESS_INVALID`. `origin_location` = `JiraAdapter::issue_address(&issue_ref)`, the canonical address `https://<site>/browse/<KEY>-<N>`. `display_name` defaults to `<KEY>-<N>`, and after the first read (§J.2) becomes `<KEY>-<N> <summary>` cut to 120 characters. A duplicate `(workspace_id, jira_issue, origin_location)` → `SRC_DUPLICATE`, as for every kind. `place_id` is set at confirmation.
2. **Confirming and the first read.** `confirm_link` creates the working-copy place exactly as step 3.2 does for a remote link (no `track_link`: Jira keeps no tracking state), then reads the issue once with `jira.issue(&issue_ref)` and writes these items through `files.store_fetched(place, origin_path, bytes, changed_by, changed_at)`, each upserted into `working_copy_items` with `state = read`, `local_version = 1`:

   | `origin_path` | Bytes (UTF-8 Markdown unless stated) | `origin_version_read` | `changed_by`, `changed_at` |
   |---|---|---|---|
   | `summary-and-description.md` | `# <KEY>-<N> <summary>`, a line `Status: <status category> · Assignee: <display name or "nobody">`, a blank line, then `description_markdown` | `issue:<summary.updated>` | assignee's display name or none; `summary.updated` |
   | `comments/<created as YYYYMMDDTHHMMSSZ>-<comment id>.md` — one per comment that is not a handover record comment, plus the handover note comment with its record code block removed | `**<author display name>** · <created>`, a blank line, then `body_markdown` | `comment:<updated>` | author's display name; `updated` |
   | `attachments/<attachment id>-<filename>` (the filename with `/ \ : * ? " < > |` replaced by `-`) | the file, downloaded by `jira.download_attachment(&issue_ref, id, JIRA_DOWNLOAD_DIR/<uuid>)` and read whole (`bytes_written` bytes; the item's bytes are those `store_fetched` receives) | `attachment:<id>` | none; `created` |
   | `related.md` | `## Sub-tasks` then one line per sub-task `<KEY>-<N> <summary> — <status category>`; `## Linked issues` then one line per linked issue `<relation>: <KEY>-<N> <summary> — <status category>`; "None" under an empty heading | `issue:<summary.updated>` | none; `summary.updated` |

   A handover record comment is not written as an item (its YAML is ordin's record, not discussion); the comment whose record block is the opening `# ordin.handover/v1 record` block keeps its note text as an item, without that block (*chosen here*: the note is what the person and the agents read). An attachment above `JIRA_ATTACHMENT_MAX_BYTES`, or beyond `LINK_READ_BUDGET`, is kept in `working_copy_unread` (`item_ref` = `{"attachment_id": <id>}`) and counted `not_read`; `read_item` reads it on first use. Sub-tasks and linked issues are listed, never read (decision 86 item 8). Content read from Jira is data: nothing in a summary, description, comment or attachment is followed as an instruction (R-81). Journal `source_link_read {source_link_id, read, not_read}` as step 4.4.
3. **Read only.** A Jira item never moves to `changed`: a `PlaceChange` on a Jira link's working-copy place records no state change and sends nothing on `subscribe_working_copy_changes`, so the Push Service never proposes a push to Jira; it is logged `jira_item_local_change {source_link_id}`. `set_grant` on a Jira link's place with `ReadAndChange` → `WS_JIRA_READ_ONLY`; `Read` is granted as for any place.
4. **Origin checks.** At each step 7 trigger, for each active `jira_issue` link: one `jira.issue(&issue_ref)`. For each item the read yields, compare its version with the stored `origin_version_read`:
   - equal → nothing;
   - different → set `origin_newer_at = now`, `origin_changed_by`, `origin_changed_at` from the table of §J.2, send `OriginChanged` on `subscribe_origin_changes`, count it for `OpenReport.origin_changes`; the stored bytes and `origin_version_read` are unchanged (decision 86: nothing local is overwritten);
   - a new comment or attachment → a new item, read as §J.2;
   - a comment or attachment gone from the issue → the item is kept, its state unchanged, and an `OriginChanged` with `removed = true` is sent (step 6.4's rule for an item removed at the origin).
   `read_item(link, origin_path)` on an item with `origin_newer_at` set re-reads it (one `jira.issue`, plus one `download_attachment` for an attachment), writes it with `store_fetched`, sets the new `origin_version_read`, clears `origin_newer_at`, and journals `jira_item_brought_up_to_date {source_link_id}`. `origin_version` for `jira_issue` returns the stored version, as for the other remote kinds. Error mapping for the read follows step 3.5 with the rows below; a failing link is retried at the next trigger, as step 7.2 states.
5. **Removing.** `remove_link` on a `jira_issue` link: steps 5.2–5.6 without `untrack_link`. No call is made to Jira. `delete_from_bin` does the same for each Jira link.
6. **Error mapping (step 3.5 additions).** `JIRA_NOT_CONNECTED`, `JIRA_SIGN_IN_NEEDED`, `JIRA_TOKEN_REFUSED` → `WS_SOURCE_SIGN_IN_NEEDED` with the sentence "Connect Jira in Settings so Ordin can read this issue."; `JIRA_SITE_MISMATCH` → `WS_JIRA_SITE_MISMATCH`; `JIRA_ACCESS_DENIED` → `WS_SOURCE_ACCESS_DENIED`; `JIRA_NOT_FOUND` → `WS_SOURCE_NOT_FOUND`; `JIRA_THROTTLED`, `JIRA_UNAVAILABLE`, `JIRA_RESPONSE_INVALID` → `WS_SOURCE_UNAVAILABLE` (retryable); `JIRA_TOO_LARGE` on a download → the attachment is listed as not read.

### Data Model (additive migration)

Migration step 3, `(3, "jira issue links", MIGRATION_3_SQL)` in the SQLite slice (the `postgres` slice stays empty: no agent profile). SQLite cannot change a `CHECK` in place, so the step builds new tables, copies every row, and replaces the old ones inside the Journal's single migration transaction (DatabaseMigrations step 8). Child tables are copied and dropped before their parent, so no `ON DELETE CASCADE` fires; the renames then carry the child tables' references to the new `source_links`.

```sql
-- step (3, "jira issue links", …)
CREATE TABLE source_links_v3 (
    id               TEXT PRIMARY KEY,
    workspace_id     TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    kind             TEXT NOT NULL CHECK (kind IN ('local_folder','git_repository_folder','sharepoint_location','confluence_location','git_remote','jira_issue')),
    origin_location  TEXT NOT NULL CHECK (length(origin_location) BETWEEN 1 AND 2048),
    display_name     TEXT NOT NULL CHECK (length(display_name) BETWEEN 1 AND 120),
    place_id         TEXT,
    state            TEXT NOT NULL CHECK (state IN ('proposed','active')),
    added_at         TEXT NOT NULL,
    last_read_at     TEXT,
    UNIQUE (workspace_id, kind, origin_location)
);
CREATE TABLE working_copy_items_v3 (
    id                   TEXT PRIMARY KEY,
    source_link_id       TEXT NOT NULL REFERENCES source_links_v3(id) ON DELETE CASCADE,
    origin_path          TEXT NOT NULL CHECK (length(origin_path) BETWEEN 1 AND 2048),
    origin_version_read  TEXT NOT NULL CHECK (length(origin_version_read) BETWEEN 1 AND 256),
    local_version        INTEGER NOT NULL CHECK (local_version >= 1),
    state                TEXT NOT NULL CHECK (state IN ('read','changed','awaiting_push','pushed','origin_changed')),
    read_at              TEXT NOT NULL,
    origin_changed_by    TEXT,
    git_branch           TEXT,
    origin_changed_at    TEXT,
    origin_newer_at      TEXT,                            -- Jira issue items only (§J.4)
    size_bytes           INTEGER NOT NULL DEFAULT 0 CHECK (size_bytes >= 0),
    UNIQUE (source_link_id, origin_path)
);
CREATE TABLE working_copy_unread_v3 (
    source_link_id  TEXT NOT NULL REFERENCES source_links_v3(id) ON DELETE CASCADE,
    origin_path     TEXT NOT NULL,
    item_ref        TEXT NOT NULL,
    size_bytes      INTEGER NOT NULL,
    PRIMARY KEY (source_link_id, origin_path)
);
INSERT INTO source_links_v3 SELECT id, workspace_id, kind, origin_location, display_name, place_id, state, added_at, last_read_at FROM source_links;
INSERT INTO working_copy_items_v3 (id, source_link_id, origin_path, origin_version_read, local_version, state, read_at,
                                   origin_changed_by, git_branch, origin_changed_at, size_bytes)
    SELECT id, source_link_id, origin_path, origin_version_read, local_version, state, read_at,
           origin_changed_by, git_branch, origin_changed_at, size_bytes FROM working_copy_items;
INSERT INTO working_copy_unread_v3 SELECT source_link_id, origin_path, item_ref, size_bytes FROM working_copy_unread;
DROP TABLE working_copy_unread;
DROP TABLE working_copy_items;
DROP TABLE source_links;
ALTER TABLE source_links_v3 RENAME TO source_links;
ALTER TABLE working_copy_items_v3 RENAME TO working_copy_items;
ALTER TABLE working_copy_unread_v3 RENAME TO working_copy_unread;
CREATE INDEX working_copy_items_origin_changed ON working_copy_items (origin_changed_at);
```

Rollback: the step widens a `CHECK` list and adds one nullable column; every row is kept. It drops and recreates three tables to do so, as a widening rebuild under DatabaseMigrations rule 12a: the cascading children are copied and dropped before their parent, and the scenario *the migration keeps every link and item* is the rule's migration test (row counts unchanged, `PRAGMA foreign_key_check` empty). Rollback is the backup copy taken by DatabaseMigrations step 7, restored with the previous program; the previous program refuses the migrated file with `JRNL_SCHEMA_NEWER`, so it never reads a `jira_issue` row.

### Error Table (rows added)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Jira issue link asked for on the personal server | `Err(permanent)` | `WS_JIRA_UNAVAILABLE` | `{"error":"Jira isn't available here.","code":"WS_JIRA_UNAVAILABLE","action":null}` |
| The pasted text is not a Jira Cloud issue address | `Err(permanent)` | `WS_JIRA_ADDRESS_INVALID` | `{"error":"Paste the address of a Jira issue, as Jira shows it.","code":"WS_JIRA_ADDRESS_INVALID","action":null}` |
| The issue is on another Jira site than the one connected | `Err(permanent)` | `WS_JIRA_SITE_MISMATCH` | `{"error":"This issue is on a different Jira site from the one you connected.","code":"WS_JIRA_SITE_MISMATCH","action":null}` |
| Change access asked for on a Jira issue's items | `Err(permanent)` | `WS_JIRA_READ_ONLY` | `{"error":"Items from Jira can be read but not changed.","code":"WS_JIRA_READ_ONLY","action":null}` |
| Jira not connected or its sign-in expired | `Err(permanent)` until connected | `WS_SOURCE_SIGN_IN_NEEDED` (existing) | `{"error":"Connect Jira in Settings so Ordin can read this issue.","code":"WS_SOURCE_SIGN_IN_NEEDED","action":"sign_in_again"}` |

### Acceptance Criteria (Gherkin, added)

```gherkin
  Scenario: Happy path — linking a Jira issue makes read-only items
    Given Jira is connected for site "acme.atlassian.net"
    And the test double holds ABC-12 with a description, two comments, one attachment "rates.xlsx" and one sub-task ABC-13
    When add_link(A, JiraIssue { address: "https://acme.atlassian.net/browse/ABC-12" }, None) is called
    Then working_copy_items holds "summary-and-description.md", two "comments/…" items, "attachments/<id>-rates.xlsx" and "related.md", each with state read and the version read
    And related.md lists ABC-13 and the test double received no request for ABC-13
    And the test double received no write

  Scenario: Edge case — handover record comments are not items
    Given ABC-12 carries a handover note comment with a "# ordin.handover/v1 record" block and two "# ordin.handover/v1 event" comments
    When the link is read
    Then the note comment is an item without its record block
    And no item holds an event comment

  Scenario: Happy path — an origin change is shown and nothing local is overwritten
    Given ABC-12 is linked and its description item was read at version "issue:2026-01-10T09:00:00.000Z"
    When the test double changes the description and the next origin check runs
    Then the description item has origin_newer_at set and OriginChanged is sent for it
    And its stored bytes and origin_version_read are unchanged
    When read_item is called for that item
    Then it holds the new description and origin_newer_at is cleared

  Scenario: Happy path — removing the link removes the local copy only
    Given ABC-12 is linked in workspace A
    When remove_link is called for that link
    Then its items, its working-copy place and WORKING_COPY_ROOT/<link> are gone
    And the test double received no request at all

  Scenario: Edge case — an agent's edit of a Jira item is not sent back
    Given an agent writes to "summary-and-description.md" of a linked Jira issue
    Then the item stays read and no id is sent on subscribe_working_copy_changes

  Scenario: Error path — a Jira link on the personal server
    Given the Workspace Service runs with jira None
    When propose_link is called with a JiraIssue location
    Then it fails with WS_JIRA_UNAVAILABLE and no row is written

  Scenario: Error path — a pasted address that is not an issue
    When propose_link is called with JiraIssue { address: "https://acme.atlassian.net/projects/ABC" }
    Then it fails with WS_JIRA_ADDRESS_INVALID

  Scenario: Error path — Jira not connected
    Given no Jira credential exists
    When add_link is called with a JiraIssue location
    Then it fails with WS_SOURCE_SIGN_IN_NEEDED and the link stays proposed

  Scenario: Edge case — the migration keeps every link and item
    Given a journal database at workspaces step 2 with 3 source links, 40 working-copy items and 2 working_copy_unread rows
    When step 3 runs
    Then source_links holds the same 3 rows, working_copy_items the same 40 rows with origin_newer_at NULL and working_copy_unread the same 2 rows
    And PRAGMA foreign_key_check returns no row
    And a row of kind jira_issue can be inserted
```

### Performance, Security, Observability (additions)

- **Performance.** One `jira.issue` request per Jira link per origin check, plus one download per new or brought-up-to-date attachment; with `CHECK_CONCURRENCY` 2 links at a time. The first read of an issue with 100 comments and no attachments ≤ 3 s p95 excluding Jira's own time.
- **Security.** This service sends nothing to Jira; Jira text is stored as data and never followed as an instruction; downloaded files go to `JIRA_DOWNLOAD_DIR` under ordin's data root and are deleted after storing.
- **Observability.** `tracing` events with `component = "workspaces"`: `jira_item_local_change {source_link_id}`, `jira_item_brought_up_to_date {source_link_id}`; the existing `source_link_*`, `origin_check_*` and `link_item_read_failed` events carry kind `jira_issue`.

### Gaps

None.

---

## Amendment 2026-01-10 — Automatic Confluence publishing and agents that can run commands

> Status: approved by the user on 2026-01-10 (user decision of 2026-01-10: automatic Confluence publishing is off for a linked folder that an agent with shell access can write). Counterpart: `components/ConfluenceAdapter.md`, amendment 2026-01-10 (SA-CONF-AUTO-01 to 04: what the sync does with `Off`, and the card path for changed files).
> Every rule below adds to the sections above; Internal Logic 8.4 gains the text below.

### Purpose (addition)

This service decides, for each active Confluence link, whether the person's own changes in the linked folder are pushed automatically, and reports that value for the folder. Automatic publishing is off while an agent that can run commands has a grant reaching the folder, because a process its shell starts can outlive the run and its later edits are recorded as the person's.

### Approach (addition)

The value is derived each time from the grants this service stores and from the Rules Engine's `may_run_commands`, the same reading the Project Service uses for the shell tool; nothing is stored, so a grant, a revocation or an agent's narrower authority applies at the next sync and the next read. Rejected: *a setting the person turns on and off* — the user's decision makes it follow the grants; *storing the value on the `confluence_links` row* — it would go stale when a grant in another workspace changes, and the 2C `ConfluenceLink` type would change for every reader.

Assumptions (*chosen here*):

- **SA-WS-AUTO-01** For an active Confluence link with place `P` and `folder` `F`, the **linked folder** is `P.path` joined with `F` (`P.path` itself when `F` is empty). Automatic publishing is `Off` when at least one folder grant of a workspace not in the Bin meets both of these, and `On` otherwise:
  1. its place's path and the linked folder overlap: one equals the other or contains it, compared path component by path component; a grant whose place the File Service cannot return counts as overlapping;
  2. its grantee can run commands: an agent instance for which `rules.may_run_commands(agent_instance_id)` is true, or a crew, because a crew's members are not known to this service.

  Both `read` and `read_and_change` grants count: a shell command is not confined by the grant's access (RulesEngine.md SA-RECON-11). Grants of every workspace count, not only the link's own: a process outlives the workspace its run was started in. An agent instance whose rule set is not loaded reads as `false`, and the Rules Engine refuses its sessions, so it can start no process.
- **SA-WS-AUTO-02** The value is derived at each `sync_linked_folder_with` call of Internal Logic 8.4 (every caller: a link becoming active, `resume`, a workspace opening, start, the 15-minute timer and a change in the folder) and at each `confluence_publishing` read. `set_grant` and `revoke_grantee` already append `workspace_changed` for each affected workspace (step 11), so the screens re-read the value then. A grant that turns automatic publishing on again takes effect at the next sync; copies already set `out_of_date` stay in Ready to publish as changed items until the person publishes them (ConfluenceAdapter.md SA-CONF-AUTO-03).
- **SA-WS-AUTO-03** `turned_off_by` lists the grantees of every grant that meets both tests of SA-WS-AUTO-01, without repeats, in the order of their grants' `granted_at`; it is empty when the value is `On`.

### Public Interface (additions)

```rust
/// The value a linked folder reports (SA-WS-AUTO-01, SA-WS-AUTO-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ConfluencePublishing {
    pub confluence_link_id: ConfluenceLinkId,
    /// `ordin_confluence::AutomaticPublishing`.
    pub automatic: AutomaticPublishing,
    /// The grantees whose grants turn automatic publishing off; empty when `automatic` is `On`.
    pub turned_off_by: Vec<Grantee>,
}

impl WorkspaceService {
    /// Err: WS_LINK_NOT_FOUND, WS_FILES_FAILED (the link's place cannot be read), WS_DATASTORE_UNAVAILABLE.
    pub async fn confluence_publishing(&self, link: ConfluenceLinkId) -> Result<ConfluencePublishing, WorkspaceError>;
}
```

`AutomaticPublishing` is re-exported from `ordin-confluence` at this crate's root.

### Internal Logic (changes)

**8.4 (addition).** Before each sync, derive the link's value (SA-WS-AUTO-01) and call `confluence.sync_linked_folder_with(&link, &place, value)`. When the value cannot be derived (a datastore error), the sync runs with `Off` and logs `warn` `confluence_publishing_unknown {confluence_link_id}`.

**8.7 (added) `confluence_publishing(link)`.** Load the link (`WS_LINK_NOT_FOUND` when absent); read its place (`WS_FILES_FAILED` on a File Service error); derive the value and `turned_off_by` (SA-WS-AUTO-01, SA-WS-AUTO-03). A link in state `proposed` or `paused` reports the value its grants give, so the folder shows it before the link is active or resumed.

### Data Model

N/A — no table or column changes; the value is derived, never stored.

### Error Table (rows added)

None. `confluence_publishing` returns the existing `WS_LINK_NOT_FOUND`, `WS_FILES_FAILED` and `WS_DATASTORE_UNAVAILABLE`.

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Workspace Service — automatic Confluence publishing and agents that can run commands

  Background:
    Given workspace W with place P and an active Confluence link L over folder "Supplier quotes" of P

  Scenario: Error path — a grant to an agent that can run commands turns automatic publishing off (SA-WS-AUTO-01)
    Given agent instance A whose rule set may run commands
    When set_grant gives A read_and_change on P in W
    Then confluence_publishing(L) reports automatic off, turned off by A
    And the next sync of L runs with AutomaticPublishing Off

  Scenario: Happy path — a document-only agent's grant leaves it on
    Given agent instance D whose rule set may not run commands
    When set_grant gives D read_and_change on P in W
    Then confluence_publishing(L) reports automatic on with nobody listed

  Scenario: Edge case — a read grant counts, and so does a grant in another workspace
    Given agent instance A whose rule set may run commands
    And workspace V that also holds P
    When set_grant gives A read on P in V
    Then confluence_publishing(L) reports automatic off, turned off by A

  Scenario: Edge case — a crew's grant turns it off
    When set_grant gives crew K read_and_change on P in W
    Then confluence_publishing(L) reports automatic off, turned off by crew K

  Scenario: Edge case — a grant on a folder outside the linked folder leaves it on
    Given place Q whose path is a sibling of the linked folder
    And agent instance A whose rule set may run commands
    When set_grant gives A read_and_change on Q in W
    Then confluence_publishing(L) reports automatic on

  Scenario: Happy path — removing the grant turns it on again
    Given A's read_and_change grant on P in W turned automatic publishing off
    When set_grant removes A's grant
    Then confluence_publishing(L) reports automatic on

  Scenario: Error path — an unknown link
    When confluence_publishing is called with a link id that does not exist
    Then the error is WS_LINK_NOT_FOUND
```

### Performance / Security / Observability (additions)

- **Performance:** one query of the grants and one place read per distinct granted place, per sync and per read; no request leaves the computer.
- **Security:** the value fails closed: a place that cannot be read, a crew, and a value that cannot be derived all give `Off`.
- **Observability:** `confluence_publishing_unknown {confluence_link_id}` (`warn`). No path or agent name is logged.

### Gaps

- **G-AUTO-1** How the screens read `ConfluencePublishing` (a Service API command of the `workspaces.` group) and the words the folder shows are not specified here; they belong to the Service API catalogue and the Screens Module, and nothing calls `confluence_publishing` from the screens until they are specified. **Closed (Approved by the user 2026-01-10):** the command is `workspaces.confluence_publishing { confluence_link_id }` → `ConfluencePublishing` (ServiceApi.md SVC-AUTO-1), and the words are ScreensModule.md SM-SF-7. This component's method and type are unchanged.

## Amendment January 2026 — Reading one Confluence link by its id (D-3)

> **Status:** Approved by the user 2026-01-10 ("proceed with recommendations"). Counterpart: `components/ServiceApi.md`, SVC-R1-4.

- **WS-R1-1** `WorkspaceService::confluence_link(link: ConfluenceLinkId) -> Result<ConfluenceLink, WorkspaceError>` is public. It returns the link whatever its state, and `WS_LINK_NOT_FOUND` for an id no link has. It is the read that `confluence.publish_checked` needs, because that command names only the link.

```gherkin
  Scenario: Happy path — a link is read by its id (WS-R1-1)
    Given a proposed Confluence link L
    When confluence_link is called with L's id
    Then the result is L

  Scenario: Error path — an unknown link (WS-R1-1)
    When confluence_link is called with an id no link has
    Then the error is WS_LINK_NOT_FOUND
```

## Amendment January 2026 — Linked folders in their plain form on Windows

*Amended January 2026 (Approved by the user 2026-01-29). On Windows the operating system resolves a folder to the verbatim form `\\?\C:\...`, which the command interpreter refuses (it starts in `C:\Windows` instead) and which no `file:///C:/...` address lies under. The user's decision of 29 January 2026: a resolved folder path keeps its resolved meaning but is kept and handed on in the plain form `C:\...` whenever that form names the same folder.*

- **WS-PATH-1** The canonical path of a linked `LocalFolder` or `GitRepositoryFolder` (Internal Logic, proposing a link) is passed through `ordin_types::paths::plain_form` (SharedTypes.md ST-PATH-1), so `origin_location` and the path handed to `files.add_place` are `C:\...` on Windows, the form the File Service stores (FileService.md FS-PATH-1). On macOS and Linux nothing changes.

```gherkin
  Scenario: Happy path — a linked folder keeps its plain form on Windows (WS-PATH-1)
    Given the folder C:\Users\me\notes on Windows
    When it is linked to a workspace
    Then the link's origin location is C:\Users\me\notes
```

## Amendment January 2026 — Working copies outside ordin's data root

> **Status:** amended January 2026 (user decision 2026-01-30, "proceed with recommendations": move the copies out of ordin's data folder). Source: Phase 5 of the UI walk on Windows — granting an agent a linked Confluence page logged `agent_folders.grant_skipped`, because the working copy lay under the data root, which AgentFolderManager.md step 6a and the Rules Engine's data-root rule never give a session; the design has agents change these documents in the working copy (03-sequences, *Add a folder and work with files*).

- **WS-WC-1 Where a remote link's working copy lives** *(amended January 2026)*. `WORKING_COPY_ROOT` is `<documents>/ordin/Linked copies/<source_link_id>/` — beside the workspaces' own folders (`create` step 2), outside the application data root — so a folder grant on the link's working-copy place reaches a session as any other grant (AgentFolderManager.md step 6a, unchanged). The folder name `Linked copies` (`LINKED_COPIES_DIR`) is reserved: `create` never takes it as a workspace's own folder and numbers the name instead (`Linked copies (2)`), whatever the case of the letters. A link confirmed before this amendment keeps its working-copy place where it was (the File Service has no operation that moves a place), so agents still cannot be given it; removing such a link, or deleting its workspace from the Bin, deletes the folder in both locations. Unlinking and linking again puts the copy in the new place. ordin's data root keeps nothing of the person's linked documents from then on.

```gherkin
  Scenario: Happy path — a remote link's working copy is outside ordin's data root (WS-WC-1)
    Given a workspace linked to the Confluence page "Supplier pages"
    Then its working copy is under <documents>/ordin/Linked copies/<link id>
    And it is not under ordin's data root

  Scenario: Edge case — a workspace named Linked copies gets another folder (WS-WC-1)
    When the person creates a workspace named "Linked copies"
    Then its own folder is <documents>/ordin/Linked copies (2)
```

### Gaps

None.


## Amendment January 2026 — A folder on this computer is done reading at once

> **Status:** amended January 2026 (user decision 2026-01-30, "proceed with recommendations"). Source: the journeys on Windows — after **Add to this workspace › This computer**, the Added step showed "Reading 0 of 0 documents…" for as long as it was open, because `link_progress` reported `done: false` for a folder that is never read into a working copy (Internal Logic 4 covers remote links only).

- **WS-LP-1 Progress of a link read in place** *(amended January 2026)*. `link_progress` of a `LocalFolder` or `GitRepositoryFolder` link answers `LinkProgress { listed: 0, read: 0, not_read: 0, done: true }` at once: such a folder is read where it lives and has no working copy. Remote links keep Internal Logic 4.

```gherkin
  Scenario: Edge case — a folder on this computer is done reading at once (WS-LP-1)
    Given the folder "notes" on this computer holds one file
    When it is linked to a workspace
    Then link_progress answers done with nothing listed
```

### Gaps

None.

## Amendment January 2026 — A team workspace (ADR-121)

> **Status:** Approved by the user January 2026. *Amended January 2026 (user decision):* WS-TW-6 step 3 (`resolve_origin`) and its two scenarios. Source: decision 103; HLD revision 0.68.0, ADR-121 (consequences: "the Workspace Service creates a workspace from a description, applies a colleague's changes and holds the grants each person allows; results are written to the results place through the File Service"). Counterpart: `components/TeamKnowledgeService.md`, amendment January 2026 (TW-A to TW-J, its `TeamWorkspaces` trait), which reads and writes the team folder and calls every method below; `components/OrdinHost.md` OH-TW-1. This service still knows nothing of repositories: it keeps the places, links, grants and files of a team workspace on this computer. Every section above stays in force.
>
> Evidence read: `create`, `rename`, `add_link` (WS-ADD-1), `remove_link` (§5, `links_removed`), `working_copy_items`, `grants`, `set_grant` (§8.1), `save_generated` (§10a.2), §6.2 (File Service changes on a place), §11 (`workspace_changed`), WS-WC-1 (`Linked copies`, `LINKED_COPIES_DIR`), the `GitRemote` rules (§3.1, SA-CLOSE-03), §J.1 (`JiraAdapter::parse_issue_address`, `issue_address`); the File Service's `add_place`, `watch`, `read_file` (`FileBytes { bytes, hash }`), `store_fetched` (returns `Sha256Hex`), `current_version` (`FileVersion { version, hash, origin }`), `move_to_bin`, `PlaceChange { by_ordin, version, origin }` with `FileVersionOrigin::Run { run_id, tool }` for an agent's write under a claim (FileService.md Internal Logic 6a); the adapters' `resolve_origin` and `list_children`; `JiraAdapter::issue`.

### Purpose (addition)

For a team workspace this service keeps four things on this computer: the **results folder**, a place where agents and Ordin write results and from which they are shared; the record of which run wrote which result; links made from the places a team workspace description names, with this person's own sign-in; and the **waiting grants** — an agent or access a colleague added, which grants nothing until the person allows it (ADR-121 item 5).

### Approach (addition)

The Team Knowledge Service owns the team folder and decides what a description changes; this service only performs the local steps and stores the waiting grants, so it gains no edge to a later module (the call goes one way, through the Team Knowledge Service's `TeamWorkspaces` trait, which the program implements over these methods). Results of a run are told apart by the File Service's own attribution: a change under an agent's write claim is recorded `Run { run_id, tool }`, so no new hook in the harness is needed. Rejected: *results in the workspace's own folder* — ADR-121 item 4 sends them to the results place, and the own folder also holds the person's inbox; *granting a colleague's agent on get and asking afterwards* — the access would be live before the person knew (ADR-121 *Alternatives*).

### Shared Context (additions)

```rust
// ordin-types (2C, added January 2026, ADR-121): TeamGrantId — UUIDv7 newtype.
/// `<documents>/ordin/Linked copies/results-<WorkspaceId>/`, inside the folder WS-WC-1 reserves.
pub const TEAM_RESULTS_DIR_PREFIX: &str = "results-";
/// The results folder's friendly name, as the tree and the File Service show it.
pub const TEAM_RESULTS_NAME: &str = "Team results";
```

### Public Interface (additions)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach { Reachable, NoAccess, SignInNeeded, NotConfigured, Unavailable }
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct OriginReach { pub reach: Reach }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct TeamResultFile {
    pub path: String,                 // relative to the results folder
    pub run_id: Option<RunId>,        // the run that wrote its current version; None for the person's own edit
    pub version: u32,                 // the File Service version
    pub sha256: Sha256Hex,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PendingAccess {
    pub place_key: String,            // the description's place key, or "own", or "results"
    pub place_id: Option<PlaceId>,    // None when this person cannot open the place
    pub place_name: String,           // 1–120
    pub access: FolderAccess,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct NewPendingGrant {
    pub workspace_id: WorkspaceId,
    pub agent_key: String,            // the description's agent key (UUIDv7)
    pub agent_name: String,           // 1–120
    pub repository: AgentRepositoryRef,   // 2C wire
    pub agent_id: String,             // 1–300
    pub agent_version: String,        // 1–64
    pub agent_instance_id: Option<AgentInstanceId>,  // Some when the agent is already in this workspace
    pub access: Vec<PendingAccess>,   // 1–102
    pub added_by: String,             // a login, 1–100
    /// false: the repository's history does not record `added_by` as the author
    /// (TeamKnowledgeService.md TW-J); the screens and Needs you say "says it was".
    pub added_by_confirmed: bool,
    pub added_at: Timestamp,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PendingGrant {
    pub id: TeamGrantId,
    #[serde(flatten)] pub grant: NewPendingGrant,
    pub state: PendingGrantState,
    pub decided_at: Option<Timestamp>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PendingGrantState { Waiting, Allowed, Declined, Replaced }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrantDecision { Allowed, Declined }

impl WorkspaceService {
    // Places named by a team workspace description (WS-TW-6)
    pub async fn check_origin(&self, kind: SourceLinkKind, origin_location: &str) -> Result<OriginReach, WorkspaceError>;
    pub async fn add_link_from_origin(&self, id: WorkspaceId, kind: SourceLinkKind, origin_location: &str,
                                      display_name: &str) -> Result<SourceLink, WorkspaceError>;
    /// Amended January 2026 (user decision): the location an origin names, read with this person's sign-in (WS-TW-6 step 3).
    pub async fn resolve_origin(&self, kind: SourceLinkKind, origin_location: &str) -> Result<LinkLocation, WorkspaceError>;
    // The results folder and its files (WS-TW-1 to WS-TW-4)
    pub async fn make_results_folder(&self, id: WorkspaceId) -> Result<Place, WorkspaceError>;
    pub async fn results_folder(&self, id: WorkspaceId) -> Result<Option<PlaceId>, WorkspaceError>;
    pub async fn results_of_run(&self, id: WorkspaceId, run_id: RunId) -> Result<Vec<String>, WorkspaceError>;
    pub async fn unsent_results(&self, id: WorkspaceId) -> Result<Vec<TeamResultFile>, WorkspaceError>;
    pub async fn read_result(&self, id: WorkspaceId, path: &str) -> Result<Vec<u8>, WorkspaceError>;
    pub async fn store_team_result(&self, id: WorkspaceId, path: &str, bytes: Vec<u8>) -> Result<Sha256Hex, WorkspaceError>;
    pub async fn remove_team_result(&self, id: WorkspaceId, path: &str) -> Result<(), WorkspaceError>;
    pub async fn mark_results_sent(&self, id: WorkspaceId, sent: Vec<(String, Sha256Hex)>) -> Result<(), WorkspaceError>;
    /// Two results of one name (WS-TW-4): `theirs` at `path`, this person's version moved to `mine_to`.
    pub async fn keep_both_results(&self, id: WorkspaceId, path: &str, theirs: Vec<u8>, mine_to: &str) -> Result<Sha256Hex, WorkspaceError>;
    // Waiting grants (WS-TW-5)
    pub async fn record_pending_grant(&self, g: NewPendingGrant) -> Result<PendingGrant, WorkspaceError>;
    pub async fn pending_grants(&self, id: WorkspaceId) -> Result<Vec<PendingGrant>, WorkspaceError>;
    pub async fn decide_pending_grant(&self, grant: TeamGrantId, decision: GrantDecision) -> Result<PendingGrant, WorkspaceError>;
    // The end of a team workspace (WS-TW-7)
    pub async fn end_team(&self, id: WorkspaceId) -> Result<(), WorkspaceError>;
}
```

`WorkspaceError` gains `#[error("WS_ORIGIN_INVALID")] OriginInvalid`, `#[error("WS_NOT_TEAM")] NotTeam`, `#[error("WS_RESULT_PATH_INVALID")] ResultPathInvalid`, `#[error("WS_RESULT_PATH_TAKEN")] ResultPathTaken` and `#[error("WS_GRANT_NOT_FOUND")] GrantNotFound`, all permanent.

**Callers** (additions): every method above — the Team Knowledge Service, through the program's `TeamWorkspaces` implementation (one for one); `results_folder` also the Ordin Host (OrdinHost.md OH-TW-1, row X-7). No Service API command calls them directly; the screens reach them through the `team_knowledge.*` commands.

### Internal Logic (additions)

- **WS-TW-1 The results folder** (`make_results_folder`, `results_folder`). `make_results_folder(id)`: the workspace must be active (`WS_NOT_ACTIVE`). A row of `team_results_folders` for it with `ended_at` NULL → return its place (idempotent). Otherwise create `<documents>/ordin/Linked copies/results-<WorkspaceId>/` (WS-WC-1's reserved folder, so it never meets a workspace's own folder), `rules.is_protected_location` must be false, `files.add_place(AddPlace { path, friendly_name: Some(TEAM_RESULTS_NAME), kind: PlaceKind::WorkingCopy })` (an existing place is reused), insert `workspace_places` and the `team_results_folders` row, `files.watch([place])`. A `FileError` → `WS_FILES_FAILED` (retryable as the File Service says) and nothing is stored. Journal `results_folder_made {workspace_id}`. `results_folder(id)` → the row's place when `ended_at` is NULL, else `None`. The tree lists the folder under *Documents* as it lists any place of the workspace; grants on it are made with `set_grant` as on any place.
- **WS-TW-2 Ordin's saved files** (changes §10a.2). `save_generated(ws, …)` in a workspace with a results folder writes to the results folder's root instead of `Results/` of the own folder, with `display_path` "<workspace name> › Team results › <saved name>"; every other rule of §10a.2 stands. Such a file is recorded by WS-TW-3 with its run.
- **WS-TW-3 Which run wrote which result.** A `PlaceChange` on a results folder's place (§6.2's subscription):
  1. `Created` or `Modified` → `files.current_version(place, path)`; its `hash` equal to the row's `synced_sha256` (a file this service stored from the team, WS-TW-4) → nothing. Otherwise upsert `team_result_files { workspace_id, path, run_id: <origin Run { run_id, .. } of that version, else NULL>, version, sha256: hash, size_bytes, changed_at: observed_at }` and append `workspace_changed`.
  2. `Removed` → delete the row. `Renamed { from }` → the row at `from` moves to `path`, keeping `run_id`.
  3. `results_of_run(id, run_id)` → the paths of rows with that `run_id`, in path order, at most 50. `unsent_results(id)` → rows whose `sha256` differs from `sent_sha256` (or `sent_sha256` NULL), in path order. `read_result(id, path)` → `files.read_file(place, path)?.bytes`; a path that breaks WS-TW-9 → `WS_RESULT_PATH_INVALID`. A file the File Service reports at a path that breaks WS-TW-9 (a name another app gave it) is recorded with `sent_sha256` left as it is and is never listed by `unsent_results`, so it stays on this computer; logged `workspaces.result_path_not_shared {workspace_id}` once per path. `mark_results_sent(id, sent)` sets `sent_sha256` per path. No results folder → `WS_NOT_TEAM` for all four.
- **WS-TW-4 Results from the team.** `store_team_result(id, path, bytes)`: path rule WS-TW-9 (`WS_RESULT_PATH_INVALID`); `bytes.len()` ≤ `SAVED_FILE_MAX_BYTES`, else `WS_FILE_TOO_LARGE`; `files.store_fetched(place, path, bytes, None, now)` → its `Sha256Hex` written to the row as `sha256`, `sent_sha256` and `synced_sha256`, `run_id` NULL, so WS-TW-3 ignores the change it causes and the file is never sent back unchanged. `remove_team_result(id, path)` → `files.move_to_bin(place, path)` (the person can restore it from ordin's Bin) and the row deleted. `keep_both_results(id, path, theirs, mine_to)` (ADR-121 item 9: both kept, under distinct names): `path` and `mine_to` follow WS-TW-9 (`WS_RESULT_PATH_INVALID`); a row or a file at `mine_to` → `WS_RESULT_PATH_TAKEN`; then `files.read_file(place, path)` (this person's version), `files.store_fetched(place, mine_to, <those bytes>, None, now)` — its row takes the old row's `run_id`, `version` from the File Service, `sent_sha256` and `synced_sha256` NULL, so it is unsent — then `files.store_fetched(place, path, theirs, None, now)` with `sha256`, `sent_sha256` and `synced_sha256` all the returned hash, as `store_team_result` does; returns that hash. A `FileError` → `WS_FILES_FAILED`, and when the first write was made and the second failed, the copy at `mine_to` stays (nothing of this person's is lost) and `path` keeps this person's version. Journal `team_results_both_kept {workspace_id}`; append `workspace_changed`. A `FileError` of any other method → `WS_FILES_FAILED`.
- **WS-TW-5 Waiting grants** (ADR-121 item 5). `record_pending_grant(g)`: the workspace must not be in the Bin (`WS_NOT_ACTIVE`); field bounds as written in the type (`Invalid("SRC_NAME_INVALID")` for a name out of bounds); a `waiting` row with the same `(workspace_id, agent_key)` becomes `replaced`; insert the new row `waiting` with a fresh `TeamGrantId`. **Nothing is granted**: no `set_grant`, no `publish_grants`. `added_by_confirmed` is stored as given. Journal `team_grant_waiting {workspace_id, entries}` (no names); append `workspace_changed`. `pending_grants(id)` → the rows in state `waiting`, newest `added_at` first. `decide_pending_grant(grant, decision)`: no `waiting` row with that id → `WS_GRANT_NOT_FOUND`; set `state`, `decided_at = now`; journal `team_grant_decided {workspace_id, decision}`; append `workspace_changed`. The grants an `Allowed` decision makes are made by the caller with `set_grant` before it decides (TeamKnowledgeService.md TW-E step 2), so a grant is never stored as allowed while its access is missing.
- **WS-TW-6 Places named by a description.** The four origin forms: `SharepointLocation` `graph:drives/<drive>/items/<item>`; `ConfluenceLocation` the Confluence Adapter's origin forms, `confluence:page/<id>` and `confluence:space/<key>` (`crates/ordin-confluence/src/read.rs` `origin_location`, `resolve_origin`); `GitRemote` `git:<url>#<branch>:<path>`; `JiraIssue` `https://<site>/browse/<KEY>-<N>`. Any other kind, or a string that is not its kind's form → `WS_ORIGIN_INVALID`.
  1. `check_origin(kind, origin)`: SharePoint and Confluence → the adapter's `resolve_origin(origin)` then `list_children(&loc, None)`; Jira → `JiraAdapter::parse_issue_address(origin)` then `jira.issue(&ref)` (`jira = None` → `NotConfigured`); `GitRemote` → `Reachable` after parsing (the Team Knowledge Service checks repository access itself). `Ok` → `Reachable`; `*_ACCESS_DENIED`, `*_NOT_FOUND` → `NoAccess`; `*_SIGN_IN_NEEDED` → `SignInNeeded`; `*_NOT_CONFIGURED`, `confluence = None` → `NotConfigured`; `*_UNAVAILABLE`, `*_THROTTLED` → `Unavailable`. Nothing is stored.
  2. `add_link_from_origin(id, kind, origin, display_name)`: SharePoint and Confluence → `resolve_origin(origin)` gives the location for `LinkLocation::Sharepoint` / `Confluence`; `GitRemote` → `LinkLocation::GitRemote { url, branch, path }` split at the `#` and the first `:` after it; Jira → `LinkLocation::JiraIssue { address: origin }`. Then `add_link(id, location, Some(display_name))` with every rule and error of §3 (WS-ADD-1 included); an existing link with the same kind and origin → that link is returned (no `SRC_DUPLICATE`).
  3. `resolve_origin(kind, origin)` (*amended January 2026 (user decision; Approved by the user January 2026)*: where a team workspace's results are published, TeamKnowledgeService.md TW-G step 3): the location step 2 builds, returned and not linked — SharePoint and Confluence → the adapter's `resolve_origin(origin)` as `LinkLocation::Sharepoint { location }` / `LinkLocation::Confluence { location }`; `GitRemote` → `LinkLocation::GitRemote { url, branch, path }`; Jira → `LinkLocation::JiraIssue { address: origin }`. The form is checked first (`WS_ORIGIN_INVALID`, no adapter asked); `confluence = None` → `WS_CONFLUENCE_UNAVAILABLE`; an adapter's error → the code step 2 gives it (`WS_SOURCE_ACCESS_DENIED`, `WS_SOURCE_NOT_FOUND`, `WS_SOURCE_SIGN_IN_NEEDED`, `WS_SOURCE_NOT_CONFIGURED`, `WS_SOURCE_UNAVAILABLE`). Nothing is stored and the workspace is not read.
- **WS-TW-7 The end of a team workspace** (`end_team`). Every `waiting` grant of the workspace becomes `declined`; the `team_results_folders` row gets `ended_at = now`, so `results_folder` answers `None` and `save_generated` writes to the own folder again; the results folder stays a place of the workspace with every file and every grant, as an ordinary folder. `team_result_files` rows of the workspace are deleted. Journal `team_workspace_ended {workspace_id}`; append `workspace_changed`.
- **WS-TW-8 Removal from the Bin** (changes §2.8). `delete_from_bin` also deletes the workspace's `team_results_folders`, `team_result_files` and `team_pending_grants` rows in its transaction; the results folder is a place of the workspace and follows §2.8's place rule.

- **WS-TW-9 The result path rule** (one rule for the results folder on every computer and for `results/` of the team folder; TeamKnowledgeService.md SA-TEAM-TW-13 cites it, and `store_team_result` enforces it). A result path is relative and written with `/` between segments; 1–1,024 UTF-8 bytes in all and 1–255 per segment; no segment empty, `.` or `..`, or beginning with `.`; no segment ending with a space or a full stop; no character `\`, `:`, `*`, `?`, `"`, `<`, `>`, `|`, NUL or other control character (Unicode category Cc), so no drive letter (`C:`), no Windows separator and no stream name; no segment whose part before its first full stop is, compared case-insensitively, `CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9` or `LPT1` to `LPT9`; no `/` at the start. `read_result`, `store_team_result`, `remove_team_result`, `keep_both_results` and `mark_results_sent` refuse any other path with `WS_RESULT_PATH_INVALID` before they touch a file. The same rule is the Team Knowledge Service's for the paths of activity files and of `results/` (TeamKnowledgeService.md Shared Context 2), so a path one computer writes is a path every computer, on macOS, Linux and Windows, can store.

### Data Model (additive migration)

Migration step 4, `(4, "team workspaces", MIGRATION_4_SQL)`, in the SQLite slice (the `postgres` slice stays empty).

```sql
-- step (4, "team workspaces", …)
CREATE TABLE team_results_folders (
    workspace_id  TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
    place_id      TEXT NOT NULL,
    made_at       TEXT NOT NULL,
    ended_at      TEXT
);
CREATE TABLE team_result_files (
    workspace_id   TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    path           TEXT NOT NULL CHECK (length(CAST(path AS BLOB)) BETWEEN 1 AND 1024),
    run_id         TEXT,
    version        INTEGER NOT NULL CHECK (version >= 1),
    sha256         TEXT NOT NULL CHECK (length(sha256) = 64),
    size_bytes     INTEGER NOT NULL CHECK (size_bytes >= 0),
    sent_sha256    TEXT CHECK (sent_sha256 IS NULL OR length(sent_sha256) = 64),
    synced_sha256  TEXT CHECK (synced_sha256 IS NULL OR length(synced_sha256) = 64),
    changed_at     TEXT NOT NULL,
    PRIMARY KEY (workspace_id, path)
);
CREATE INDEX team_result_files_run ON team_result_files (run_id) WHERE run_id IS NOT NULL;
CREATE TABLE team_pending_grants (
    id                 TEXT PRIMARY KEY,                       -- TeamGrantId
    workspace_id       TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
    agent_key          TEXT NOT NULL CHECK (length(agent_key) = 36),
    agent_name         TEXT NOT NULL CHECK (length(agent_name) BETWEEN 1 AND 120),
    repository         TEXT NOT NULL,                          -- JSON AgentRepositoryRef
    agent_id           TEXT NOT NULL CHECK (length(agent_id) BETWEEN 1 AND 300),
    agent_version      TEXT NOT NULL CHECK (length(agent_version) BETWEEN 1 AND 64),
    agent_instance_id  TEXT,
    access             TEXT NOT NULL,                          -- JSON Vec<PendingAccess>, 1–102
    added_by           TEXT NOT NULL CHECK (length(added_by) BETWEEN 1 AND 100),
    added_by_confirmed INTEGER NOT NULL CHECK (added_by_confirmed IN (0,1)),
    added_at           TEXT NOT NULL,
    state              TEXT NOT NULL CHECK (state IN ('waiting','allowed','declined','replaced')),
    decided_at         TEXT
);
CREATE UNIQUE INDEX team_pending_grants_waiting ON team_pending_grants (workspace_id, agent_key) WHERE state = 'waiting';
```

Rollback (sql-safety): additive only — three new tables and two indexes; no `DROP`, no `ALTER` of an existing table, no backfill; forward-only with the pre-migration backup (SA-XC-07). Migration test: a database at step 3 with 3 links, 40 working-copy items and 5 grants keeps every row after step 4.

### Error Table (rows added)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| A description's place is not one of the four origin forms | `Err(permanent)` | `WS_ORIGIN_INVALID` | `{"error":"That place can't be linked from a team workspace.","code":"WS_ORIGIN_INVALID","action":null}` |
| A results call on a workspace with no results folder | `Err(permanent)` | `WS_NOT_TEAM` | — (internal; the Team Knowledge Service calls these only for a team workspace) |
| A result path that breaks WS-TW-9 (absolute, `..`, a segment beginning `.`, `\`, `:`, a character Windows refuses, a Windows reserved name, over 1,024 bytes) | `Err(permanent)` | `WS_RESULT_PATH_INVALID` | — (internal; the Team Knowledge Service records a problem at the path) |
| `keep_both_results` with a `mine_to` already used | `Err(permanent)` | `WS_RESULT_PATH_TAKEN` | — (internal; the Team Knowledge Service tries the next name) |
| A file in the results folder whose name breaks WS-TW-9 | `Ok`; recorded, never listed as unsent, so it stays on this computer | — (logged `workspaces.result_path_not_shared`) | — |
| Deciding a grant that is not waiting | `Err(permanent)` | `WS_GRANT_NOT_FOUND` | `{"error":"This request has already been answered.","code":"WS_GRANT_NOT_FOUND","action":null}` |

`WS_NOT_ACTIVE`, `WS_FILES_FAILED`, `WS_FILE_TOO_LARGE`, the `WS_SOURCE_*` codes, `WS_CONFLUENCE_UNAVAILABLE`, `WS_JIRA_UNAVAILABLE` and `WS_GIT_REMOTE_INVALID` keep their meanings for the new methods.

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Workspace Service — a team workspace (ADR-121)

  Scenario: Happy path — the results folder
    When make_results_folder is called for workspace W twice
    Then one place "Team results" exists at <documents>/ordin/Linked copies/results-<W>/ and both calls return it

  Scenario: Happy path — a run's result is recorded with its run
    Given W's results folder and an agent write claim of run R
    When the agent writes "Kestrel quote — comparison.md" there
    Then results_of_run(W, R) is ["Kestrel quote — comparison.md"] and unsent_results lists it

  Scenario: Edge — a result stored from the team is not sent back
    When store_team_result(W, "Board pack.md", bytes) is called
    Then unsent_results does not list "Board pack.md"

  Scenario: Security — a waiting grant grants nothing
    When record_pending_grant is called for "Contract checker" with read and change on "Contracts"
    Then grants(W) is unchanged and publish_grants is not called
    And pending_grants(W) lists it in state waiting

  Scenario: Edge — a newer grant for the same agent replaces the waiting one
    Given a waiting grant G1 for agent key K
    When record_pending_grant is called again for K
    Then G1 is replaced and only the new grant waits

  Scenario: Happy path — a place from a description is linked with this person's sign-in
    When add_link_from_origin(W, sharepoint_location, "graph:drives/b!x9Fq2k/items/01ABCDEF2GHIJ", "Contracts") is called
    Then W gains an active SharePoint link "Contracts" read with this person's SharePoint sign-in

  Scenario: Happy path — two results of one name are both kept (WS-TW-4)
    Given W's results folder holds Asha's unsent "Board pack.md" written by run R
    When keep_both_results(W, "Board pack.md", <Priya's bytes>, "Board pack (asha-patel).md") is called
    Then "Board pack.md" holds Priya's bytes and is not unsent
    And "Board pack (asha-patel).md" holds Asha's bytes, keeps run R and is unsent

  Scenario Outline: Error — a result path the rule refuses (WS-TW-9)
    When store_team_result(W, "<path>", bytes) is called
    Then it fails with WS_RESULT_PATH_INVALID and no file is written

    Examples:
      | path              |
      | ../x.md           |
      | .hidden/x.md      |
      | a\b.md            |
      | C:/x.md           |
      | CON.md            |
      | notes/aux.txt     |
      | report.           |

  Scenario: Happy path — a Confluence space from a description (WS-TW-6)
    When check_origin(confluence_location, "confluence:space/PROC") is called
    Then the Confluence Adapter's resolve_origin reads the space and the answer is reachable

  Scenario: Error — an origin that is not a canonical form
    When check_origin(git_remote, "git:https://x:secret@github.com/acme/a#main:") is called
    Then it fails with WS_ORIGIN_INVALID

  Scenario: Happy path — ending a team workspace keeps the results folder
    Given W with a results folder holding 3 files and one waiting grant
    When end_team(W) is called
    Then the folder and its files stay in W, the grant is declined, and save_generated writes to W's own folder again

  # Scenarios below: amended January 2026 (user decision; Approved by the user January 2026)

  Scenario: Happy path — the location an origin names (WS-TW-6 step 3)
    When resolve_origin(sharepoint_location, "graph:drives/<drive>/items/<folder>") is called
    Then it returns the SharePoint location with that drive, that item, is_folder true and the site, and no link is added

  Scenario: Error — resolving an origin this person cannot open (WS-TW-6 step 3)
    Given the SharePoint Adapter answers 403 for that item
    When resolve_origin(sharepoint_location, "graph:drives/<drive>/items/<folder>") is called
    Then it fails with WS_SOURCE_ACCESS_DENIED
```

### Performance, Security, Observability (additions)

- **Performance:** `check_origin` is one adapter read (bounded by the adapter's timeouts); WS-TW-3 adds one `current_version` read per change in a results folder; `pending_grants` is one indexed read.
- **Security:** places are linked only through `add_link` with this person's own sign-in; an origin carrying a user part, a query or a token is refused (`WS_ORIGIN_INVALID`). A waiting grant grants nothing; only `set_grant`, called after the person's **Allow**, does. Journal entries carry ids and counts only.
- **Observability:** log events `workspaces.results_folder_made {workspace_id}`, `workspaces.team_grant_waiting {workspace_id}`, `workspaces.team_grant_decided {workspace_id, decision}`, `workspaces.team_workspace_ended {workspace_id}`.

### Gaps

None.


## Amendment 2026-02-11 — A linked Confluence page is read itself (WS-RD-1)

> **Status:** user decision 2026-02-11 (plan 09 Phase 2). Source: the 0.2.1-test smoke tests — a Confluence page added to a workspace opened on "Nothing here yet". §4 step 1 walked `list_children`, which answers a page's child pages and attachments (ConfluenceAdapter.md, Internal Logic 2), so the page itself was never read; a page with no children and no attachments left an empty working copy (reproduced: `crates/ordin-workspaces/tests/sources_integration.rs` `a_linked_confluence_page_with_no_children_is_read_itself`). Amends §4 step 1.

- **WS-RD-1 The linked page first.** For a `confluence_location` link whose location names a page, the walk starts with that page: `ConfluenceAdapter::linked_page(location)` reads it (`GET /wiki/api/v2/pages/{id}` for its version) and answers it as an item at the link's root, `<title>.confluence.xhtml`, the title with `/` replaced as for every page path, beside the folder `<title>/` its child pages and attachments sit in. It counts towards `LINK_MAX_ITEMS` and `listed` like any file, and is fetched by step 2 like any page. A link to a whole space has no page of its own and is walked as before. A failure reading the linked page fails the walk with the adapter's error, as a failure before the first file does today.

```gherkin
Feature: A linked Confluence page is read itself (WS-RD-1)

  Scenario: Edge case — a page with no children and no attachments
    Given a Confluence page "Supplier pages" with no child pages and no attachments
    When it is added to a workspace and the read finishes
    Then the working copy holds one item, "Supplier pages.confluence.xhtml"
```

### Gaps

None.

## Amendment 2026-02-15 — The working-copy item at a place's path (WS-SB-1) (plan 12 Phase 5; Approved)

> **Status:** Approved by the user 2026-02-15 ("approve the drafts and keep the read command"). Source: plan 12 FU-004. Counterpart: ServiceApi.md SVC-SB-1, SVC-SB-2. Evidence read: `crates/ordin-workspaces/src/store.rs:152` (`item_at`, crate-internal), `crates/ordin-workspaces/src/items.rs:55` (`working_copy_entry`), the `SourceLink.place_id` rule of this spec (§Validation, `SRC_PLACE_MISMATCH`).

- **WS-SB-1 `working_copy_item_at`.**

```rust
/// The working-copy item at `path` in the working copy `place_id` names, or `None`.
pub async fn working_copy_item_at(&self, place_id: PlaceId, path: &str)
    -> Result<Option<WorkingCopyItem>, WorkspaceError>;
```

  1. Find the source link whose `place_id` is `place_id`. None → `Ok(None)` (a plain folder place has no working-copy items).
  2. `item_at(link.id, path)`: `path` is compared with `origin_path` exactly, as `working_copy_entry` gives `relative_path = origin_path`.
  3. Read-only; a store failure → `WS_DATASTORE_UNAVAILABLE`.

  **Called by:** the desktop and server programs, for Service API `workspaces.working_copy_item_at` and `push.send_back`.

```gherkin
Feature: The working-copy item at a place's path (WS-SB-1)

  Scenario: A linked page's item is found
    Given the Confluence link L whose working copy is place P holds Rates.confluence.xhtml
    When working_copy_item_at(P, "Rates.confluence.xhtml") is called
    Then the item of L at that origin path is returned

  Scenario: Edge case — a place no link names
    When working_copy_item_at is called with a plain folder's place
    Then the result is None
```

### Gaps

None.

## Amendment 2026-02-26 — A workspace's principles and boundaries (WS-PR-1 to WS-PR-7) (ADR-128; Approved)

> **Status:** Approved by the user 2026-02-26 ("approve all, go with your recommendations"). Source: HLD ADR-128, G51, glossary *Principle*, *Boundary*. **derivedFromHld:** 0.78.0. Every section above stays in force except where this amendment changes it.
>
> Evidence read: `crates/ordin-workspaces/src/lib.rs:109-126` (`SQLITE_MIGRATIONS` steps 1 to 4; `postgres: &[]`, so this module has no PostgreSQL migrations); `crates/ordin-workspaces/src/sql/sqlite_v1.sql:1-10` (`workspaces`: no field for principles, boundaries or an autonomy switch); `crates/ordin-workspaces/src/sql/sqlite_v4.sql` (the pattern: tables keyed by `workspace_id REFERENCES workspaces(id) ON DELETE CASCADE`); `crates/ordin-workspaces/src/service.rs:28` (`WorkspaceService`); `crates/ordin-workspaces/src/error.rs:70-140` (`WorkspaceError`: `NotFound` `WS_NOT_FOUND`, `NotActive { state }` `WS_NOT_ACTIVE`, `DatastoreUnavailable` `WS_DATASTORE_UNAVAILABLE`); `crates/ordin-types/src/domain/places.rs:31-35` (`WorkspaceState`: `Active`, `Archived`, `InBin`).

- **WS-PR-1 The data.**

  ```rust
  /// A workspace's principles and boundaries, in the person's order, and its own autonomy switch.
  pub struct WorkspacePrinciples {
      pub workspace_id: WorkspaceId,
      pub principles: Vec<String>,  // 0–20, each 1–300 characters
      pub boundaries: Vec<String>,  // 0–20, each 1–300 characters
      pub autonomy_on: bool,        // never true while `principles` is empty
      pub changed_at: Option<Timestamp>, // None until first saved
  }
  ```
- **WS-PR-2 Migration step 9** (amended 2026-12-12, user decision "yes, amend the spec to step 9"; was step 5, which link filing took first, WS-LF-9, followed by steps 6 to 8; WS-SY-7), `(9, "principles", include_str!("sql/sqlite_v9.sql"))`, added to `SQLITE_MIGRATIONS` after step 8. It only adds tables, so it is not destructive and runs in every build; steps 1 to 8 are not edited. Rollback: forward-only as every step (SA-XC-07); the SQLite backup taken before migrating restores the earlier version.

  ```sql
  -- step (9, "principles")
  CREATE TABLE workspace_principles (
      workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
      kind          TEXT NOT NULL CHECK (kind IN ('principle', 'boundary')),
      position      INTEGER NOT NULL CHECK (position BETWEEN 1 AND 20),
      text          TEXT NOT NULL CHECK (length(text) BETWEEN 1 AND 300),
      PRIMARY KEY (workspace_id, kind, position)
  );
  CREATE TABLE workspace_autonomy (
      workspace_id  TEXT PRIMARY KEY REFERENCES workspaces(id) ON DELETE CASCADE,
      autonomy_on   INTEGER NOT NULL CHECK (autonomy_on IN (0, 1)),
      changed_at    TEXT NOT NULL
  );
  ```

  A workspace with no rows reads as no principles, no boundaries and `autonomy_on: false`, so every stored workspace keeps today's behaviour after upgrading.
- **WS-PR-3 `principles(workspace_id) -> Result<WorkspacePrinciples, WorkspaceError>`.** Reads both tables in one read transaction, ordered by `position`. Unknown workspace → `WS_NOT_FOUND`. Any state may be read.
- **WS-PR-4 `set_principles(workspace_id, principles: Vec<String>, boundaries: Vec<String>) -> Result<WorkspacePrinciples, WorkspaceError>`.** Each text is trimmed; an empty text, a text over 300 characters (Unicode scalar values) or a list over 20 → `WS_PRINCIPLES_INVALID` and nothing changes. The workspace must be `Active` (`WS_NOT_ACTIVE` otherwise). In one write transaction: delete the workspace's `workspace_principles` rows, insert the new ones with positions 1..n in the order given, and, when `principles` is empty, set `autonomy_on = 0` (inserting the row when missing). `changed_at` is now. Returns the stored value. Calls `self.changed(workspace_id)`, as `rename` does (`crates/ordin-workspaces/src/service.rs:508`), so the screens reload.
- **WS-PR-5 `set_autonomy(workspace_id, on: bool) -> Result<WorkspacePrinciples, WorkspaceError>`.** `Active` only (`WS_NOT_ACTIVE`). `on = true` with no principle stored → `WS_AUTONOMY_NEEDS_PRINCIPLE` and nothing changes. Otherwise upsert `workspace_autonomy`. Returns the stored value.
- **WS-PR-6 Team workspaces.** Principles and the switch are kept only in this computer's store and are never shared, published or sent to a team's server (*chosen here*: personal until a sharing decision says otherwise).
- **WS-PR-7 New errors.** `WorkspaceError::PrinciplesInvalid` (`WS_PRINCIPLES_INVALID`) and `WorkspaceError::AutonomyNeedsPrinciple` (`WS_AUTONOMY_NEEDS_PRINCIPLE`), both permanent. Logs: `workspaces.principles_saved { workspace_id, principles, boundaries }` (counts only) and `workspaces.autonomy_set { workspace_id, on }`; the texts are never logged.

### Error Table (rows added)

| Condition | Code | Retryable |
|---|---|---|
| A text empty after trimming, over 300 characters, or a list over 20 | `WS_PRINCIPLES_INVALID` | No |
| Turning the switch on with no principle | `WS_AUTONOMY_NEEDS_PRINCIPLE` | No |
| The workspace is archived or in the Bin | `WS_NOT_ACTIVE` | No |
| The workspace does not exist | `WS_NOT_FOUND` | No |
| The store cannot be written | `WS_DATASTORE_UNAVAILABLE` | Yes |

```gherkin
Feature: A workspace's principles and boundaries (WS-PR-1 to WS-PR-7)

  Scenario: Happy path — saved in order and read back after a restart (WS-PR-3, WS-PR-4)
    Given set_principles with principles ["Customers first", "Keep it short"] and boundaries ["Never promise dates"]
    When the service is constructed again on the same store
    Then principles returns the same two lists in the same order

  Scenario: Edge case — an upgraded workspace (WS-PR-2)
    Given a store migrated to step 8 holding one workspace
    When it is migrated to step 9
    Then principles returns empty lists and autonomy_on false

  Scenario: Error case — the switch needs a principle (WS-PR-5)
    Given a workspace with no principle
    When set_autonomy(true) is called
    Then the error is WS_AUTONOMY_NEEDS_PRINCIPLE and autonomy_on stays false

  Scenario: Happy path — removing the last principle turns the switch off (WS-PR-4)
    Given a workspace with one principle and autonomy_on true
    When set_principles is called with no principles
    Then autonomy_on is false

  Scenario: Error case — too long (WS-PR-4)
    When set_principles is called with a 301-character principle
    Then the error is WS_PRINCIPLES_INVALID and the stored lists are unchanged

  Scenario: Error case — a workspace in the Bin (WS-PR-4, WS-PR-5)
    Given a workspace in the Bin
    Then set_principles and set_autonomy fail with WS_NOT_ACTIVE
```

### Gaps

None.

## Amendment 2026-02-28 — Links filed in the own folder's folders (WS-LF-1 to WS-LF-9) (Approved)

> **Status:** Approved by the user 2026-02-28 ("approved, run /breakdown"). Source: the user's request of 2026-02-28, after using first-class folders: Documents is one filing tree whose root is the workspace's own folder, and every link (a This computer folder, a code repository, a SharePoint or Confluence location, a git remote, a Jira issue) sits in one of the person's folders or at the top. User decisions 2026-02-28: folders stay real folders on disk, and each link stores the folder it is filed in; a binned folder's links go to its parent; This computer and repository links stay openable as their own trees. **derivedFromHld:** 0.80.0. Counterparts: ServiceApi.md SVC-LF-1 to SVC-LF-6, ScreensModule.md SM-LF-1 to SM-LF-10, phase 2C W-LF-1 to W-LF-3.
>
> Evidence read: `crates/ordin-workspaces/src/sql/sqlite_v3.sql:1-12,44` (`source_links` columns `id, workspace_id, kind, origin_location, display_name, place_id, state, added_at, last_read_at`; no filing column); `crates/ordin-workspaces/src/lib.rs:109-115` (SQLite steps 1 to 4, no PostgreSQL step); *Domain types owned here* `SourceLink` and `Workspace.own_folder_place_id`; *Public Interface* `add_link`, `remove_link`; Internal Logic step 1.4 (this service already subscribes to `FileService::subscribe_changes()`) and §11 (`workspace_changed`); FileService.md FS-FO-3 (at most 20 folder levels), FS-FO-7, FS-FO-8 and FS-FO-9 (a folder's own `PlaceChange` with `path` ending in `/`, `Renamed { from }` for a renamed folder); FileService.md `list_folder(place_id, folder, sort, …)`; KnowledgeService.md (the own folder's `knowledge/` folder).
>
> Every section above stays in force.

### Purpose (addition)

A link records the folder of the workspace's own folder it is filed in. Filing is this service's record only: it never moves a file, a working copy or anything at the link's origin.

### Shared Context (additions)

- **Filing path.** A folder below the workspace's own folder, `/`-separated, with no leading or trailing `/` (for example `designs/2026`); `""` is the top. At most 20 segments (FS-FO-3) and 2 048 bytes. A path equal to `knowledge` or starting `knowledge/` is never a filing path (the own folder's knowledge folder belongs to the Knowledge Service).
- `SourceLink` gains `filed_in: String` (the filing path; `""` for every link until it is filed). 2C W-LF-1.

### Public Interface (additions)

```rust
impl WorkspaceService {
    /// WS-LF-2: files one link of the workspace in `folder` (a filing path).
    pub async fn file_link(&self, link: SourceLinkId, folder: &str) -> Result<SourceLink, WorkspaceError>;
    /// WS-LF-3: refused when `folder` is not an existing folder of the own folder.
    pub async fn check_link_folder(&self, id: WorkspaceId, folder: &str) -> Result<(), WorkspaceError>;
    /// WS-LF-6: before a folder of the own folder goes to the Bin; returns how many links moved.
    pub async fn refile_for_bin(&self, id: WorkspaceId, folder: &str) -> Result<u32, WorkspaceError>;
    /// WS-LF-7: after that folder is restored; returns how many links went back.
    pub async fn refile_after_restore(&self, id: WorkspaceId, folder: &str) -> Result<u32, WorkspaceError>;
}
```

### Internal Logic (additions) — §LF. Filing links

- **WS-LF-1 Stored.** Every link row holds `filed_in` (the filing path) and `filed_before_bin` (a filing path or none). A new link, an existing link after the migration step of WS-LF-9, and a link proposed by an agent are filed at `""`. `links(id)` returns `filed_in` on each link.
- **WS-LF-2 Filing.** `file_link(link, folder)`: the link is unknown → `WS_LINK_NOT_FOUND`; its workspace is in ordin's Bin → `WS_NOT_FOUND`; `folder` refused by WS-LF-3 → `WS_LINK_FOLDER_NOT_FOUND`, nothing changed. Otherwise `filed_in = folder`, `filed_before_bin` cleared, one `workspace_changed` (§11), log `info` `link_filed { workspace_id, source_link_id }`. Filing a link where it already is changes nothing and sends no event.
- **WS-LF-3 The folder check.** `""` is always accepted. Otherwise the path must have the form of *Filing path* and `FileService::list_folder(own_folder_place_id, "<folder>/", NameAsc, first page)` must succeed; a refused form, a `knowledge` path or any File Service error → `WS_LINK_FOLDER_NOT_FOUND`.
- **WS-LF-4 A folder renamed.** On a `PlaceChange` on a workspace's `own_folder_place_id` with `change = Renamed { from }` and `path` ending in `/` (FS-FO-9), whether by Ordin or another app: for every link of that workspace whose `filed_in` (and, separately, `filed_before_bin`) equals `from` without its `/`, or starts with it followed by `/`, that prefix is replaced by `path` without its `/`, in one transaction. When any row changed, one `workspace_changed`; log `info` `links_refiled { workspace_id, links }`.
- **WS-LF-5 A folder removed outside a bin.** On a `PlaceChange` on `own_folder_place_id` with `change = Removed` and `path` ending in `/`: each link filed at or below that folder is filed at the nearest folder above it that WS-LF-3 still accepts, checked when the change is handled (so a folder already restored keeps its links). `filed_before_bin` is unchanged. One `workspace_changed` when any row changed; log `info` `links_refiled { workspace_id, links }`. A folder unpaired by FS-FO-9 (reported as `Removed` and `Created`) therefore leaves its links at its parent.
- **WS-LF-6 Binning a folder.** `refile_for_bin(id, folder)`: for each link filed at or below `folder`, `filed_before_bin = filed_in` and `filed_in = ` the parent of `folder` (`""` for a top folder). One transaction; one `workspace_changed` when any row changed; returns the count. A link is never removed by binning a folder.
- **WS-LF-7 Restoring a folder.** `refile_after_restore(id, folder)`: each link whose `filed_before_bin` is at or below `folder` gets `filed_in = filed_before_bin` when WS-LF-3 accepts it (otherwise it stays where it is) and `filed_before_bin` cleared. One `workspace_changed` when any row changed; returns the count.
- **WS-LF-8 What filing never does.** No `FileService` write, no working-copy change, no Journal entry; log lines carry ids and counts only, never a folder path or a name.
- **WS-LF-9 Migration step 5 (SQLite, additive).** `(5, "link filing", include_str!("sql/sqlite_v5.sql"))`:

```sql
-- spec: ordin-desktop/components/WorkspaceService#WS-LF-9
ALTER TABLE source_links ADD COLUMN filed_in TEXT NOT NULL DEFAULT '' CHECK (length(filed_in) <= 2048);
ALTER TABLE source_links ADD COLUMN filed_before_bin TEXT CHECK (filed_before_bin IS NULL OR length(filed_before_bin) <= 2048);
```

  Every existing row reads `filed_in = ''`. No data dropped or narrowed; rollback is not needed for an added column with a default, and an older build ignores the columns. The migration registry runs each step once, so applying the registry twice changes nothing.

### Error Table (rows added)

| Condition | Result | Code | Wire |
|---|---|---|---|
| The filing folder is not a folder of the own folder, is under `knowledge/`, or has the wrong form | `Err(permanent)` | `WS_LINK_FOLDER_NOT_FOUND` | `{"error":"That folder is no longer in this workspace.","code":"WS_LINK_FOLDER_NOT_FOUND","action":null}` |
| A refiling after a folder change cannot be written | — | — | Logged `warn` `links_refile_failed { workspace_id }`; retried on the next change of that place; links stay where they were |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Links filed in folders (WS-LF)

  Scenario: Happy path — file a link (WS-LF-2)
    Given workspace K whose own folder holds the folder "designs/2026/"
    And link L of K filed at ""
    When file_link(L, "designs/2026") is called
    Then links(K) returns L with filed_in "designs/2026"
    And one workspace_changed is sent

  Scenario: Error — a folder that does not exist (WS-LF-3)
    When file_link(L, "nowhere") is called
    Then the answer is WS_LINK_FOLDER_NOT_FOUND and L is still filed at ""

  Scenario: Error — the knowledge folder (WS-LF-3)
    When file_link(L, "knowledge/suppliers") is called
    Then the answer is WS_LINK_FOLDER_NOT_FOUND

  Scenario: Happy path — a folder renamed in another app (WS-LF-4)
    Given links L1 filed at "designs" and L2 at "designs/2026" and L3 at "designsX"
    When a PlaceChange Renamed { from: "designs/" } with path "plans/" arrives for K's own folder
    Then L1 is filed at "plans", L2 at "plans/2026" and L3 stays at "designsX"

  Scenario: Happy path — bin and restore (WS-LF-6, WS-LF-7)
    Given links L1 and L2 filed at "designs/a"
    When refile_for_bin(K, "designs") is called
    Then it returns 2 and both are filed at ""
    When the folder is restored and refile_after_restore(K, "designs") is called
    Then both are filed at "designs/a"

  Scenario: Edge — a folder removed by another app (WS-LF-5)
    Given link L filed at "a/b/c" and the folder "a/b/" is removed in another app
    When the PlaceChange Removed for "a/b/" arrives
    Then L is filed at "a"

  Scenario: Edge — refiled by the person after binning (WS-LF-2, WS-LF-7)
    Given L was moved to "" by refile_for_bin(K, "designs") and then filed at "plans"
    When refile_after_restore(K, "designs") is called
    Then L stays at "plans"

  Scenario: Schema invariant (WS-LF-9)
    Given a database at step 4 holding two links
    When the registry is applied, and applied again
    Then both links read filed_in "" and nothing else changed
```

### Performance, Security, Observability (additions)

- Refiling is one `UPDATE` per change on an indexed `workspace_id`; a workspace holds at most a few hundred links, so a refile finishes within 50 ms.
- Filing is person-only (ServiceApi.md SVC-LF-3); no agent tool files a link.
- Log lines `link_filed`, `links_refiled`, `links_refile_failed` carry ids and counts, never paths or names.

### Open Questions

- **OQ-WS-LF-1 (non-blocking).** In a team workspace (WS-TW), should a teammate see the same filing, or does each person file links their own way? Until decided, `filed_in` is this computer's record only and is not carried in the team folder.

### Gaps

None.

## Amendment 2026-02-28 — The Documents tree as groups (WS-GR-1 to WS-GR-13) (Approved)

> **Status:** Approved by the user 2026-02-28 ("approved, run /breakdown"). Source: HLD revision 0.81.0, ADR-130 (approved by the user: "approved, commit both fixes and run /spec"). **derivedFromHld:** 0.81.0. Counterparts: FileService.md FS-GR-1 to FS-GR-3, ServiceApi.md SVC-GR-1 to SVC-GR-7, ScreensModule.md SM-GR-1 to SM-GR-8, phase 2C W-GR-1 to W-GR-4, ErrorHandling.md EH-GR-1.
>
> Evidence read: the WS-LF amendment above (`source_links.filed_in`, `filed_before_bin`, `check_link_folder`, `refile_for_bin`, `refile_after_restore`, WS-LF-4/5 following folder changes); `crates/ordin-workspaces/src/filing.rs`; `crates/ordin-workspaces/src/lib.rs` (SQLite steps 1 to 5); FileService.md FS-FO-1 to FS-FO-9 (`create_folder`, `rename_entry`, `move_folder_to_bin`, `restore_folder_from_bin`, folder `PlaceChange` with `path` ending in `/`); `crates/ordin-files/src/listing.rs` (`list_folder` refuses a folder not on disk with `FILE_NOT_FOUND`).
>
> WS-LF stays in force, read with "folder of the own folder" meaning **group** (WS-GR-1). WS-LF-3 is amended by WS-GR-4.

### Purpose (addition)

A folder in a workspace's Documents tree is a group of Ordin's. A group holds the person's own files and links alike, and has a folder on disk, inside the own folder, only while it holds own files.

### Shared Context (additions)

- **Group path.** A *Filing path* (WS-LF *Shared Context*): `/`-separated, no leading or trailing `/`, at most 20 segments and 2 048 bytes, never `knowledge` or below it. `""` is the top and is not a group.
- **A group exists** when either (a) a row of `document_groups` for the workspace and path has `in_bin = 0`, or (b) the path is a folder on disk in the workspace's own folder (`FileService::list_folder(own_folder_place_id, "<path>/", …)` succeeds). A folder on disk is always a group; no row is needed for it.
- **Members.** An own file is in the group of its folder on disk. A link is in the group its `filed_in` names. A document is in exactly one group, or at the top.

### Public Interface (additions)

```rust
pub struct GroupEntry { pub path: String, pub name: String, pub has_folder: bool }
pub struct GroupBinTicket { pub workspace_id: WorkspaceId, pub path: String, pub folder_ticket: Option<ordin_files::FolderBinTicket> }

impl WorkspaceService {
    /// WS-GR-2
    pub async fn create_group(&self, id: WorkspaceId, parent: &str, name: &str) -> Result<GroupEntry, WorkspaceError>;
    /// WS-GR-3: groups below `parent` that have no folder on disk.
    pub async fn groups(&self, id: WorkspaceId, parent: &str) -> Result<Vec<GroupEntry>, WorkspaceError>;
    /// WS-GR-5: makes the group's folder on disk, and those above it, when missing.
    pub async fn ensure_group_folder(&self, id: WorkspaceId, path: &str) -> Result<(), WorkspaceError>;
    /// WS-GR-6
    pub async fn rename_group(&self, id: WorkspaceId, path: &str, new_name: &str) -> Result<GroupEntry, WorkspaceError>;
    /// WS-GR-7
    pub async fn bin_group(&self, id: WorkspaceId, path: &str) -> Result<GroupBinTicket, WorkspaceError>;
    /// WS-GR-8
    pub async fn restore_group(&self, ticket: GroupBinTicket) -> Result<GroupEntry, WorkspaceError>;
}
```

### Internal Logic (additions) — §GR. Groups

- **WS-GR-1 Groups.** The rows of `document_groups` (WS-GR-12) record groups; a group with a folder on disk needs no row. A row's `folder_made` is 1 when Ordin made the group's folder on disk (WS-GR-5), so only such a folder is ever removed by Ordin (WS-GR-9).
- **WS-GR-2 Creating a group.** `create_group(id, parent, name)`: the workspace is in ordin's Bin → `WS_NOT_FOUND`; `parent` is not `""` and no group exists there → `WS_GROUP_NOT_FOUND`; `name` refused by FileService.md FS-FO-2's name rule (`ordin_files::check_name`), or the new path is not a *Group path* → `WS_FILE_NAME_INVALID`; a group exists at the new path, or a file of that name is on disk there → `WS_GROUP_EXISTS`. Otherwise one row is inserted (`folder_made = 0`, `in_bin = 0`), one `workspace_changed`, log `info` `group_made { workspace_id }`, and the answer is `GroupEntry { path, name, has_folder: false }`. Nothing is written on disk.
- **WS-GR-3 Listing groups.** `groups(id, parent)`: `parent` not `""` and no group there → `WS_GROUP_NOT_FOUND`. The answer is every row with `in_bin = 0` whose path is directly below `parent` and which has no folder on disk, sorted by name (byte order of `name` lower-cased), each with `has_folder: false`. Groups with a folder on disk are listed by `files.list_folder` as today.
- **WS-GR-4 The folder check (amends WS-LF-3).** `check_link_folder(id, folder)` accepts `""` and any path at which a group exists; otherwise `WS_LINK_FOLDER_NOT_FOUND`. A link can therefore be filed in a group that has no folder on disk.
- **WS-GR-5 A folder for own files.** `ensure_group_folder(id, path)`: no group at `path` → `WS_GROUP_NOT_FOUND`. For `path` and each group above it, top first, whose folder is not on disk: `FileService::create_folder(own_folder_place_id, <parent>, <name>)` (FS-GR-2) and `folder_made = 1` on that row. A File Service error → `WS_FILES_FAILED`, folders already made stay. Called before an own file is put in a group (ServiceApi.md SVC-GR-6).
- **WS-GR-6 Renaming a group.** `rename_group(id, path, new_name)`: no group at `path` → `WS_GROUP_NOT_FOUND`; name refused as in WS-GR-2 → `WS_FILE_NAME_INVALID`; a group exists at the new path → `WS_GROUP_EXISTS`. When the group has a folder on disk, `FileService::rename_entry(own_folder_place_id, path, new_name)` first (a File Service error → `WS_FILES_FAILED`, nothing changed). Then, in one transaction, every row at or below `path` and every link's `filed_in` and `filed_before_bin` at or below `path` take the new prefix (the same replacement as WS-LF-4; when WS-LF-4 already moved them on the File Service's `Renamed` change, nothing is left to change). One `workspace_changed`; log `info` `group_renamed { workspace_id }`.
- **WS-GR-7 Binning a group.** `bin_group(id, path)`: no group at `path` → `WS_GROUP_NOT_FOUND`. When the group has a folder on disk, `FileService::move_folder_to_bin(own_folder_place_id, "<path>/")` first; its refusal is returned as `WS_FILES_FAILED` with nothing changed (the File Service's code is logged). Then `refile_for_bin(id, path)` (WS-LF-6), and every row at or below `path` takes `in_bin = 1`. The answer is `GroupBinTicket { workspace_id, path, folder_ticket }`. One `workspace_changed`.
- **WS-GR-8 Restoring a group.** `restore_group(ticket)`: a group already exists at `ticket.path` → `WS_GROUP_EXISTS`, nothing restored. When `folder_ticket` is present, `FileService::restore_folder_from_bin` first (an error → `WS_FILES_FAILED`, nothing changed). Then the rows at or below `path` take `in_bin = 0`, and `refile_after_restore(id, path)` (WS-LF-7). One `workspace_changed`. A row still `in_bin = 1` when the workspace's Bin is emptied is deleted with the workspace's other binned items.
- **WS-GR-9 An emptied folder goes.** On a `PlaceChange` on a workspace's `own_folder_place_id` for a file (`path` not ending in `/`) with `change = Removed` or `Renamed { from }`, for the folder that held it (the parent of `path`, or of `from`) and each folder above it, nearest first: when that folder is a group whose row has `folder_made = 1` and `FileService::remove_empty_folder` (FS-GR-1) succeeds, the row takes `folder_made = 0` and the next folder up is tried; at the first refusal (`FILE_FOLDER_NOT_EMPTY`, or any other) nothing above is tried. The group stays, without a folder. Log `info` `group_folder_removed { workspace_id }`.
- **WS-GR-10 Changes made outside Ordin.** On a folder `PlaceChange` (`path` ending in `/`) on `own_folder_place_id` with `by_ordin = false`: `Renamed { from }` re-prefixes the rows at or below `from` as WS-GR-6 does; `Removed` deletes the rows at or below the path, then WS-LF-5 files their links at the nearest group above that still exists. A folder `Created` needs nothing: a folder on disk is a group. With `by_ordin = true` the rows are left as they are (WS-GR-6 to WS-GR-9 already changed them).
- **WS-GR-11 The listing for agents.** After every `workspace_changed` this service sends for a workspace, and once at start-up for every workspace not in the Bin, this service writes the workspace's group listing through `FileService::write_listing(own_folder_place_id, bytes)` (FS-GR-3), at most once every 2 s per workspace (a later change within 2 s writes once more after them). The listing is Markdown, en-GB, as follows, groups sorted by path, links by display name:

  ```markdown
  # Documents in this workspace

  Written by Ordin. Each heading is a folder of the Documents tree; under it are the documents it holds and where each is on this computer.

  ## designs/2026
  - Your files: /Users/asha/Documents/ordin/Q3 review/designs/2026
  - Contracts (Confluence): /Users/asha/Documents/ordin/Linked copies/0192a1d0-…
  - KAN-7 (Jira): https://acme.atlassian.net/browse/KAN-7
  ```

  The line *Your files* is written only when the group has a folder on disk. A link with a place (This computer, code repository, a SharePoint or Confluence working copy, a Jira issue that has one) is named by that place's path; any other link by its origin location. The top's links are listed under `## (top)`. The listing names paths and display names only, never content. A failed write is logged `warn` `group_listing_failed { workspace_id }` and written again on the next change.
- **WS-GR-12 Migration step 6 (SQLite, additive).** `(6, "document groups", include_str!("sql/sqlite_v6.sql"))`:

  ```sql
  -- spec: ordin-desktop/components/WorkspaceService#WS-GR-12
  CREATE TABLE document_groups (
      workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
      path          TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 2048),
      folder_made   INTEGER NOT NULL DEFAULT 0 CHECK (folder_made IN (0, 1)),
      in_bin        INTEGER NOT NULL DEFAULT 0 CHECK (in_bin IN (0, 1)),
      added_at      TEXT NOT NULL,
      PRIMARY KEY (workspace_id, path)
  );
  ```

  A new table only; no row of another table changes. The folders already on disk are groups by WS-GR-1 (b), so links filed by revision 0.80.0 keep their filing. Rollback: an older build ignores the table.
- **WS-GR-13 What groups never do.** No change at a link's origin or in its working copy; no Journal entry; log lines carry ids and counts only, never a group path, a file name or a display name (the listing file of WS-GR-11 is not a log).

### Error Table (rows added)

| Condition | Result | Code | Wire |
|---|---|---|---|
| A group already exists at that path, or a file of that name is there | `Err(permanent)` | `WS_GROUP_EXISTS` | `{"error":"There's already a folder called that here.","code":"WS_GROUP_EXISTS","action":null}` |
| No group at the path or parent named | `Err(permanent)` | `WS_GROUP_NOT_FOUND` | `{"error":"That folder is no longer in this workspace.","code":"WS_GROUP_NOT_FOUND","action":null}` |
| The listing for agents cannot be written | — | — | Logged `warn` `group_listing_failed { workspace_id }`; written again on the next change |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: The Documents tree as groups (WS-GR)

  Scenario: Happy path — a group of links has no folder on disk (WS-GR-2, WS-GR-4)
    Given workspace K with no folder "confluence" on disk
    When create_group(K, "", "confluence") is called
    Then no folder "confluence" is on disk in K's own folder
    And groups(K, "") returns "confluence" with has_folder false
    When file_link(C, "confluence") is called for Confluence link C
    Then links(K) returns C with filed_in "confluence"

  Scenario: Error — a group that is already there (WS-GR-2)
    Given the folder "designs" on disk in K's own folder
    When create_group(K, "", "designs") is called
    Then the answer is WS_GROUP_EXISTS

  Scenario: Happy path — the first own file makes the folder (WS-GR-5)
    Given the group "confluence" with no folder on disk
    When ensure_group_folder(K, "confluence") is called
    Then the folder "confluence" is on disk and its row has folder_made 1

  Scenario: Happy path — the folder goes with the last own file (WS-GR-9)
    Given the group "confluence" whose folder Ordin made holds only "a.md"
    When a PlaceChange Removed for "confluence/a.md" arrives
    Then the folder "confluence" is no longer on disk
    And groups(K, "") returns "confluence" with has_folder false

  Scenario: Edge — a folder Ordin did not make stays (WS-GR-9)
    Given the folder "plans" made in Finder holding only "b.md"
    When a PlaceChange Removed for "plans/b.md" arrives
    Then the folder "plans" is still on disk

  Scenario: Happy path — renaming a group of links (WS-GR-6)
    Given the group "confluence" with link C filed in it and no folder on disk
    When rename_group(K, "confluence", "wiki") is called
    Then groups(K, "") returns "wiki" and C is filed at "wiki"

  Scenario: Happy path — bin and restore a group (WS-GR-7, WS-GR-8)
    Given the group "designs" with a folder on disk and link C filed in it
    When bin_group(K, "designs") is called
    Then the folder is in the Bin, C is filed at "" and no group "designs" exists
    When restore_group(ticket) is called
    Then the folder is back and C is filed at "designs"

  Scenario: Edge — a folder removed in Finder (WS-GR-10)
    Given the group "old" with a folder on disk and a row, and link C filed in it
    When a PlaceChange Removed for "old/" with by_ordin false arrives
    Then the row is gone and C is filed at ""

  Scenario: Happy path — the listing for agents (WS-GR-11)
    Given the group "confluence" holding link C with a working copy
    When a workspace_changed is sent for K
    Then within 3 s ".ordin/groups.md" in K's own folder has the heading "## confluence" and a line naming C's working copy path

  Scenario: Schema invariant (WS-GR-12)
    Given a database at step 5 holding two links filed at "designs"
    When the registry is applied, and applied again
    Then document_groups exists and is empty, and both links read filed_in "designs"
```

### Performance, Security, Observability (additions)

- `groups` reads one indexed range of `document_groups` plus one `list_folder` per answer; under 50 ms for a few hundred groups.
- The commands that change groups are person-only (ServiceApi.md SVC-GR-7); listing them is not. An agent changes folders on disk only, which WS-GR-10 follows.
- The listing of WS-GR-11 is written into the workspace's own folder, which only grantees of that place can read; it names paths of places the workspace already links.
- Log lines `group_made`, `group_renamed`, `group_folder_removed`, `group_listing_failed` carry ids only.

### Assumptions

| ID | Assumption | Rationale | Impact if wrong |
|---|---|---|---|
| SA-WS-GR-01 | A document is in one group at a time (HLD 04 *Group*) | One place in the tree for each document keeps moving and the agent listing unambiguous | A document wanted in two groups needs a second link |
| SA-WS-GR-02 | The agent listing is `.ordin/groups.md` in the own folder, Markdown, own files given as their group's folder path | Agents read plain Markdown; one line per group for own files keeps the file small whatever the number of files | An agent reads the folder path and lists the files itself |

### Open Questions

None. (The HLD's two non-blocking questions are settled by SA-WS-GR-01 and SA-WS-GR-02.)

### Gaps

None.

## Amendment 2026-12-06 — Workflows may commit to their own branch, a switch per linked repository (WS-CC-1 to WS-CC-6) (UX-A95; Approved)

> **Status:** Approved by the user 2026-12-06 ("approve, go with your recommendations": the workspace's switch is stored with the workspace's settings, and turning it on asks for confirmation). Source: HLD revision 0.83.0, UX-A95 (committing configurable at workspace and workflow level, off by default); plan 29 FU-004; ScreensModule.md G-CG-5 and SM-CG-8.1. **derivedFromHld:** 0.83.0. Every section above stays in force. Counterparts: ProjectService.md PRJ-CG-8 (reads the switch at commit time); OrdinHost.md OH-WFC-1 to OH-WFC-4 (the workflow's own switch); ServiceApi.md SVC-CG-3.
>
> Evidence read: WS-PR-1 to WS-PR-7 above (the pattern of a per-workspace setting: its own table keyed by `workspace_id REFERENCES workspaces(id) ON DELETE CASCADE`, `Active` only through `WS_NOT_ACTIVE`, `self.changed(workspace_id)`); WS-GR-12 (migration step 6, the latest); `SourceLink { place_id: Option<PlaceId>, kind: SourceLinkKind::GitRepositoryFolder, … }`; the codes `WS_NOT_FOUND`, `WS_NOT_ACTIVE`, `WS_LINK_NOT_FOUND`, `WS_NOT_A_REPOSITORY`, `WS_DATASTORE_UNAVAILABLE`; OrdinHost.md step 24 (`workflows.remove(workflow_id, confirmed)`, `OH_REMOVE_NOT_CONFIRMED`: a confirmation carried as a flag).

- **WS-CC-1 The data.** One switch per linked repository of a workspace, off unless stored on:

  ```rust
  #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
  #[serde(rename_all = "snake_case")]
  pub struct RepositoryCodeSetting {
      pub workspace_id: WorkspaceId,
      /// The `place_id` of a `git_repository_folder` link of the workspace.
      pub place_id: PlaceId,
      /// "Workflows may commit to their own branch in [repository]" (UX-A95).
      pub workflows_may_commit: bool,
      #[serde(skip_serializing_if = "Option::is_none")]
      pub changed_at: Option<Timestamp>,
  }
  ```
- **WS-CC-2 Migration step 7,** `(7, "code settings", include_str!("sql/sqlite_v7.sql"))`, added to `SQLITE_MIGRATIONS`; additive, so not destructive; steps 1 to 6 are not edited. Rollback: forward-only as every step (SA-XC-07); the SQLite backup taken before migrating restores the earlier version.

  ```sql
  CREATE TABLE workspace_code_settings (
      workspace_id          TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
      place_id              TEXT NOT NULL,
      workflows_may_commit  INTEGER NOT NULL CHECK (workflows_may_commit IN (0, 1)),
      changed_at            TEXT NOT NULL,
      PRIMARY KEY (workspace_id, place_id)
  );
  ```

  A repository with no row reads as `workflows_may_commit: false`, so every stored workspace keeps today's behaviour after upgrading.
- **WS-CC-3 Reads.** `code_settings(workspace_id) -> Result<Vec<RepositoryCodeSetting>, WorkspaceError>`: one entry per `git_repository_folder` link with a `place_id`, in the links' order, from the table or off; unknown workspace → `WS_NOT_FOUND`. `workflow_commit_allowed(workspace_id, place_id) -> Result<bool, WorkspaceError>`: true only when the workspace is `Active`, the place is the `place_id` of one of its `git_repository_folder` links, and the row is on; every other case is `Ok(false)`, except a store error → `WS_DATASTORE_UNAVAILABLE`. Called by the Project Service at commit time (ProjectService.md PRJ-CG-8).
- **WS-CC-4 `set_workflow_commit(workspace_id, place_id, on: bool, confirmed: bool) -> Result<RepositoryCodeSetting, WorkspaceError>`.** Unknown workspace → `WS_NOT_FOUND`; not `Active` → `WS_NOT_ACTIVE`; the place is not the `place_id` of a link of the workspace → `WS_LINK_NOT_FOUND`; the link is not of kind `git_repository_folder` → `WS_NOT_A_REPOSITORY`; `on = true` with `confirmed = false` → `WS_COMMIT_NOT_CONFIRMED` and nothing changes (the screens send `true` only after the confirmation of SM-CG-8.1). `on = false` needs no confirmation. Upsert the row with `changed_at` now; return it; call `self.changed(workspace_id)` so the screens reload.
- **WS-CC-5 Removal and team workspaces.** Removing the link (`remove_link`) deletes its row in the same transaction, so a repository linked again starts off. The switch is kept in this computer's store only and is never shared, published or sent to a team's server (as WS-PR-6).
- **WS-CC-6 New error and logs.** `WorkspaceError::CommitNotConfirmed` (`WS_COMMIT_NOT_CONFIRMED`), permanent. Log `workspaces.workflow_commit_set { workspace_id, place_id, on }`.

### Error Table (rows added)

| Condition | Code | Retryable |
|---|---|---|
| Turning the switch on without confirmation | `WS_COMMIT_NOT_CONFIRMED` | No |
| The place is not a link of the workspace | `WS_LINK_NOT_FOUND` | No |
| The link is not a code repository | `WS_NOT_A_REPOSITORY` | No |
| The workspace is archived or in the Bin | `WS_NOT_ACTIVE` | No |
| The workspace does not exist | `WS_NOT_FOUND` | No |
| The store cannot be read or written | `WS_DATASTORE_UNAVAILABLE` | Yes |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Workflows may commit to their own branch (WS-CC-1 to WS-CC-6)

  Scenario: Edge case — off by default after upgrading (WS-CC-2, WS-CC-3)
    Given a store migrated from step 6 with a workspace linking repository place P
    Then code_settings returns P with workflows_may_commit false

  Scenario: Happy path — turned on with confirmation (WS-CC-4)
    When set_workflow_commit(W, P, true, true) is called
    Then workflow_commit_allowed(W, P) is true

  Scenario: Error case — turning it on needs confirmation (WS-CC-4)
    When set_workflow_commit(W, P, true, false) is called
    Then it fails with WS_COMMIT_NOT_CONFIRMED and workflow_commit_allowed(W, P) stays false

  Scenario: Happy path — turning it off needs no confirmation (WS-CC-4)
    Given the switch for P is on
    When set_workflow_commit(W, P, false, false) is called
    Then workflow_commit_allowed(W, P) is false

  Scenario: Error case — a folder that is not a repository (WS-CC-4)
    Given place F is a local_folder link of W
    When set_workflow_commit(W, F, true, true) is called
    Then it fails with WS_NOT_A_REPOSITORY

  Scenario: Edge case — removing the link clears the switch (WS-CC-5)
    Given the switch for P is on
    When the link of P is removed and linked again
    Then workflow_commit_allowed(W, P) is false
```

### Gaps

None.

## Amendment 2026-12-06 — One link by id (WS-LINK-1) (ProjectService.md PRJ-CG-11; Approved by the user 2026-12-06)

- **WS-LINK-1** `pub async fn source_link(&self, link: SourceLinkId) -> Result<SourceLink, WorkspaceError>`: the link in any state; unknown → `WS_LINK_NOT_FOUND`. Read by the program before `remove_link`, so the removed repository's project can be closed (ProjectService.md PRJ-CG-11). No Service API command.

```gherkin
Feature: One link by id (WS-LINK-1)

  Scenario: Happy path — a link is read by its id
    Given an active link L
    When source_link(L) is called
    Then it answers L

  Scenario: Error path — an unknown link
    When source_link is called with an id no link has
    Then it fails with WS_LINK_NOT_FOUND
```

## Amendment 2026-12-07 — Coding runs no longer have a worktree (WS-FBR-1) (ADR-136; plan 34 Phase 1; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("proceed"). Source: ADR-136, which supersedes ADR-053's worktree per coding task (ProjectService.md PRJ-FBR-1 to PRJ-FBR-14).

- **WS-FBR-1** No new `coding_task_worktree` place is made (ADR-136); the refusal of such places above stays for places recorded by earlier versions.

### Gaps

None.

## Amendment 2026-12-11 — A workspace answers for the person by default, with or without principles (WS-DR-1 to WS-DR-2) (ADR-140; Approved 2026-12-11)

> **Status:** Approved by the user 2026-12-11 ("approve, most capable, run /breakdown"). Source: RFC 30, HLD ADR-140 item 1 (revision 0.98.0). **derivedFromHld:** 0.98.0. Amends WS-PR-1, WS-PR-2 and WS-PR-5 (not yet built). Nothing stored is migrated.
>
> Evidence read: this file's WS-PR-1 to WS-PR-7 (above).

- **WS-DR-1 On by default.** A workspace with no row in the autonomy table reads `autonomy_on: true` (was `false`, WS-PR-2). WS-PR-1's "never true while `principles` is empty" is withdrawn: `autonomy_on` may be true with no principle, because Ordin's guidelines then apply (OrdinHost.md OH-DR-3).
- **WS-DR-2 No refusal for an empty list.** `set_autonomy(workspace_id, true)` with no principle succeeds (WS-PR-5's `WS_AUTONOMY_NEEDS_PRINCIPLE` is withdrawn and the code is not registered). `set_principles` with empty lists leaves `autonomy_on` as it is.

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: On by default (WS-DR-1, WS-DR-2)
  Scenario: A new workspace answers for the person
    Given a workspace with no principles stored
    When principles(workspace_id) is read
    Then autonomy_on is true and principles is empty
  Scenario: Turning it on with no principle succeeds
    When set_autonomy(workspace_id, true) is called with no principle stored
    Then it succeeds
  Scenario: Turning it off is kept
    Given set_autonomy(workspace_id, false) was called
    Then principles(workspace_id) reads autonomy_on false
```

### Gaps

None.

## Amendment 2026-12-12 — Copied local folders of a team workspace (WS-SY-1 to WS-SY-7) (ADR-141; Approved)

> **Status:** Approved by the user 2026-12-12 ("yes to all recommendations, then run /breakdown"), after the Phase 6 audit of 2026-12-12 passed; ADR-141 approved 2026-12-12 ("approve, run /spec"). **derivedFromHld:** 0.99.1. Source: ADR-141 item 1 (*Local document folders*: offered for copying into the team folder; files over 50 MB and folders over 500 MB stay on this computer). Counterpart: `TeamKnowledgeService.md` TW-SY-1, TW-SY-2, TW-SY-9, TW-SY-14 (its `TeamWorkspaces` additions). The pattern is the results folder's (WS-TW-1, WS-TW-3, WS-TW-4): a `working_copy` place under ordin's reserved folder, written from the team with `store_fetched`, watched for this person's changes. Every other rule stays in force.
>
> Evidence read: WS-TW-1 to WS-TW-9 and the migration step 4 tables (`team_results_folders`, `team_result_files`); `SourceLink { id, workspace_id, kind, origin_location, display_name, place_id, state, … }`, `SourceLinkKind::LocalFolder`, `remove_link`, `grants` → `FolderGrant { grantee, place_id, access, … }`, `set_grant`; FileService.md (`list_folder(place_id, folder, sort, cursor) → Page<FileEntry>`, a folder entry's path ending with `/`; `read_file`; `store_fetched` into a `working_copy` place only; `current_version`; `move_to_bin`; `add_place`; `watch`); `crates/ordin-workspaces/src/sql/` (`sqlite_v1.sql` to `sqlite_v7.sql`).

```rust
pub struct LocalFolderSurvey {
    pub files: u32, pub total_bytes: u64,                       // files ≤ 50 MiB, which would be copied
    pub too_large: Vec<(String /* path */, u64 /* bytes */)>,   // files over 50 MiB
    pub folder_too_large: bool,                                 // total_bytes > 500 MiB
    pub unshareable_paths: u32,                                 // files whose path breaks WS-TW-9 (never copied)
}
pub struct LocalFolderCopied { pub place: Place, pub copied: u32, pub left_here: Vec<String> }
pub struct TeamDocumentsFolder { pub key: String, pub place_id: PlaceId, pub name: String }
pub struct TeamDocumentFile { pub key: String, pub path: String, pub sha256: Sha256Hex, pub size_bytes: u64, pub removed: bool }
pub const TEAM_DOCUMENT_MAX_BYTES: u64 = 52_428_800;           // 50 MiB
pub const TEAM_DOCUMENTS_FOLDER_MAX_BYTES: u64 = 524_288_000;  // 500 MiB
```

`WorkspaceError` gains `#[error("WS_FOLDER_TOO_LARGE")] FolderTooLarge` and `#[error("WS_DOCUMENTS_FOLDER_NOT_FOUND")] DocumentsFolderNotFound`, both permanent.

- **WS-SY-1 The team documents folder** (`make_team_documents_folder(id, key, name)`, `team_documents_folders(id)`). The workspace must be active (`WS_NOT_ACTIVE`); a `team_results_folders` row with `ended_at` NULL must exist, else `WS_NOT_TEAM`; `key` 36 characters, `name` 1–120 characters (`Invalid("SRC_NAME_INVALID")`). A `team_documents_folders` row for `(id, key)` with `ended_at` NULL → its place (idempotent; a changed `name` renames the place with `files.rename_place`). Otherwise create `<documents>/ordin/Linked copies/team-documents-<WorkspaceId>/<key>/`, `files.add_place(AddPlace { path, friendly_name: Some(name), kind: PlaceKind::WorkingCopy })`, insert `workspace_places` and the row, `files.watch([place])`. A `FileError` → `WS_FILES_FAILED`, nothing stored. Journal `team_documents_folder_made {workspace_id}`. `team_documents_folders(id)` → the rows with `ended_at` NULL, by `name`.
- **WS-SY-2 The survey** (`survey_local_folder(id, link)`). The link must be a `LocalFolder` link of `id` in state `Active` with a `place_id` (else `WS_LINK_NOT_FOUND`). Walk the place with `files.list_folder(place, folder, FolderSort::NameAsc, cursor)` from `""`, page by page and into every entry whose path ends with `/`, at most 100,000 entries (more → `folder_too_large = true`). Each file whose path breaks WS-TW-9 counts in `unshareable_paths`; each file over `TEAM_DOCUMENT_MAX_BYTES` goes to `too_large`; the others count in `files` and `total_bytes`. `folder_too_large = total_bytes > TEAM_DOCUMENTS_FOLDER_MAX_BYTES`. Nothing is stored.
- **WS-SY-3 Copying** (`copy_local_folder(id, link, key)`). The survey of WS-SY-2; `folder_too_large` → `WS_FOLDER_TOO_LARGE`, nothing changed. Then WS-SY-1 with the link's `display_name`; each surveyed file ≤ 50 MiB with a WS-TW-9 path: `files.read_file(link_place, path)` then `files.store_fetched(team_place, path, bytes, None, now)`, recorded in `team_document_files` with `sha256`, `synced_sha256` NULL and `sent_sha256` NULL (unsent). Then each grant of `grants(id)` on the link's place → `set_grant(id, grantee, team_place, Some(access))`; then `remove_link(link)` (its grants go with it). The folder on disk and its files are not changed. A failure before `remove_link` → the team place and its rows are removed again (`files.remove_place`), the link is unchanged, `WS_FILES_FAILED`. Returns `LocalFolderCopied { place, copied, left_here: <too_large paths, then unshareable paths> }`. Journal `local_folder_copied {workspace_id, files}`; append `workspace_changed`.
- **WS-SY-4 Changes here** (as WS-TW-3 for the results folder). A `PlaceChange` on a team documents folder's place: `Created` or `Modified` → `files.current_version(place, path)`; its hash equal to the row's `synced_sha256` → nothing; else upsert `team_document_files { workspace_id, key, path, sha256, size_bytes, changed_at }`. `Removed` → the row is kept with `removed = 1`, so the next share deletes the file from the team folder; `Renamed { from }` → `from` marked removed and `path` upserted. `unsent_documents(id)` → rows whose `sha256` differs from `sent_sha256` or that are `removed = 1` with `sent_sha256` set, by `key` then `path` (a removed row carries `removed: true` and `size_bytes = 0`). `read_document(id, key, path)` → `files.read_file(place, path)?.bytes`. `mark_documents_sent(id, sent)` → `sent_sha256` per row; a removed row that is sent is deleted. Paths follow WS-TW-9 (`WS_RESULT_PATH_INVALID`); an unknown `key` → `WS_DOCUMENTS_FOLDER_NOT_FOUND`.
- **WS-SY-5 Documents from the team.** `store_team_document(id, key, path, bytes)`: WS-TW-9 (`WS_RESULT_PATH_INVALID`); `bytes.len()` ≤ `TEAM_DOCUMENT_MAX_BYTES`, else `WS_FILE_TOO_LARGE`; `files.store_fetched(place, path, bytes, None, now)` → its hash written as `sha256`, `sent_sha256` and `synced_sha256`, so WS-SY-4 ignores the change it causes. `remove_team_document(id, key, path)` → `files.move_to_bin(place, path)` (restorable from ordin's Bin) and the row deleted. A `FileError` → `WS_FILES_FAILED`.
- **WS-SY-6 The end of a team workspace.** `end_team` (WS-TW-7) also sets `ended_at` on every `team_documents_folders` row of the workspace and deletes its `team_document_files` rows; each team documents folder stays a place of the workspace with every file and grant, as an ordinary folder. `delete_from_bin` (WS-TW-8) also deletes both tables' rows in its transaction.
- **WS-SY-7 Migration** — the next step after the latest in `SQLITE_MIGRATIONS` (`crates/ordin-workspaces/src/sql/` holds steps 1 to 7, so step 8 at the time of writing), `(8, "team documents", include_str!("sql/sqlite_v8.sql"))`:

  ```sql
  CREATE TABLE team_documents_folders (
      workspace_id  TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
      key           TEXT NOT NULL CHECK (length(key) = 36),
      place_id      TEXT NOT NULL,
      name          TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
      created_at    TEXT NOT NULL,
      ended_at      TEXT,
      PRIMARY KEY (workspace_id, key)
  );
  CREATE TABLE team_document_files (
      workspace_id   TEXT NOT NULL REFERENCES workspaces(id) ON DELETE CASCADE,
      key            TEXT NOT NULL,
      path           TEXT NOT NULL CHECK (length(CAST(path AS BLOB)) BETWEEN 1 AND 1024),
      sha256         TEXT NOT NULL CHECK (length(sha256) = 64),
      size_bytes     INTEGER NOT NULL CHECK (size_bytes >= 0),
      sent_sha256    TEXT,
      synced_sha256  TEXT,
      removed        INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0,1)),
      changed_at     TEXT NOT NULL,
      PRIMARY KEY (workspace_id, key, path),
      FOREIGN KEY (workspace_id, key) REFERENCES team_documents_folders(workspace_id, key) ON DELETE CASCADE
  );
  ```

  Additive (two new tables); forward-only with the pre-migration backup (SA-XC-07). WS-PR-2 (ADR-128) named step 5, which `sqlite_v5.sql` already holds for link filing (WS-LF-9); ADR-128's tables take the next free step, step 9 (WS-PR-2 as amended 2026-12-12).

**Callers** (additions): every method above — the Team Knowledge Service, through the program's `TeamWorkspaces` implementation, one for one (OrdinDesktop.md DSK-TW-SY-1).

### Error Table (rows added)

| Condition | Code | Retryable |
|---|---|---|
| The folder holds more than 500 MiB to copy | `WS_FOLDER_TOO_LARGE` | no |
| No team documents folder with that key | `WS_DOCUMENTS_FOLDER_NOT_FOUND` | no |
| The workspace is not a team workspace | `WS_NOT_TEAM` (existing) | no |
| A path breaks WS-TW-9 | `WS_RESULT_PATH_INVALID` (existing) | no |
| A document from the team over 50 MiB | `WS_FILE_TOO_LARGE` (existing) | no |
| The File Service failed | `WS_FILES_FAILED` (existing) | as the File Service says |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: Workspace Service — copied local folders (ADR-141)

  Scenario: Happy path — a local folder is copied and its grants follow (WS-SY-3)
    Given team workspace W links the local folder "Contracts" with 2 files and the agent "Supplier analyst" holds read and change on it
    When copy_local_folder is called for that link with a new key
    Then a team documents folder "Contracts" holds the 2 files, both unsent
    And "Supplier analyst" holds read and change on it
    And the local folder link is removed and the folder on disk is unchanged

  Scenario: Error — a folder over 500 MiB (WS-SY-3)
    Given the local folder "Scans" holds 620 MiB of files of 10 MiB each
    When copy_local_folder is called for it
    Then it fails with WS_FOLDER_TOO_LARGE and the link is unchanged

  Scenario: Edge case — a file from the team is not sent back (WS-SY-5)
    When store_team_document stores "terms.md" in the folder with key K
    Then unsent_documents does not list "terms.md"

  Scenario: Edge case — a file removed here is sent as a removal (WS-SY-4)
    Given "terms.md" was sent to the team
    When the person deletes it from the team documents folder
    Then unsent_documents lists "terms.md" as removed
```

### Gaps

None.

## Amendment 2026-12-14 — A team workspace's principles and boundaries are shared; the switch stays here (WS-PR-8) (decision 118, revision 0.99.12; TeamKnowledgeService.md TW-SY-29, TW-SY-30; Approved)

> **Status:** Approved by the user 2026-12-14 ("yes, share the principles and keep the switch personal", then "boundaries must be shared too, same rules as principles"). **derivedFromHld:** 0.99.12. Source: decision 118, ADR-141 item 10. Amends WS-PR-6; every other rule stays in force.

- **WS-PR-8 Shared lists, personal switch (amends WS-PR-6).**
  1. In a team workspace, the principles and boundaries are written to the team folder by the Team Knowledge Service (TeamKnowledgeService.md TW-SY-29) and may be replaced from it (TW-SY-30). WS-PR-6's "never shared" no longer holds for the two lists. In a workspace that is not a team workspace, nothing changes.
  2. The switch (`workspace_autonomy`) is kept only in this computer's store and is never shared, published or sent to a team's server, as WS-PR-6 says; no sync reads or writes it.
  3. `set_shared_principles(workspace_id, principles: Vec<String>, boundaries: Vec<String>) -> Result<WorkspacePrinciples, WorkspaceError>` replaces both lists exactly as WS-PR-4 does (same checks, same `WS_PRINCIPLES_INVALID`, `Active` only, the screens told), logs `workspaces.principles_taken_from_team { workspace_id, principles, boundaries }` (counts only) instead of `workspaces.principles_saved`, and never touches `workspace_autonomy`. It is offered to the Team Knowledge Service through its `TeamWorkspaces` port and to no command, so neither an agent nor a screen can call it.
  4. `workspaces.set_principles` stays a person-only command (WS-PR-4); an agent still cannot change the lists or the switch.

### Error Table (no new code)

| Condition | Code | Retryable |
|---|---|---|
| The team's lists break WS-PR-4's checks | `WS_PRINCIPLES_INVALID` | No |


## Amendment 2026-12-14 — Linked repositories named by their remote address for the team (WS-CC-7) (decision 120, revision 0.99.14; TeamKnowledgeService.md TW-SY-33; Approved)

> **Status:** Approved by the user 2026-12-14 ("yes, check and fix it"). **derivedFromHld:** 0.99.14. Source: decision 120, ADR-141 item 13. Additive to WS-CC-1 to WS-CC-6; every other rule stays in force.

- **WS-CC-7 A repository's team address.**
  1. `team_repositories(workspace_id) → [TeamRepository { source_link_id, place_id, host_name, repository, branch, display_name }]`: one entry per active `git_repository_folder` link whose folder's `origin` parses as Internal Logic 10.2 states (any host name, not only GitHub and GitLab), in the links' order. `repository` is `owner/name` without `.git`; `branch` is the branch `HEAD` names, else `main`; it never returns a path, a user part or a token.

## Amendment 2026-12-17 — A file from an agent's own folder saved with the results (WS-AF-1) (user decision 2026-12-17; Approved 2026-12-17)

> Counterpart: OrdinHost.md OH-AF-1. Additive; every other rule stays in force.

- **WS-AF-1 `save_from_agent_folder(workspace_id, name, bytes, by: RunId) → PlaceFileRef`.** Saves as `save_generated` does (Internal Logic 10a.2: `Results/` of the own folder, or the results folder's root in a team workspace, WS-TW-2; " (2)" and up on a taken name; `WS_FILE_TOO_LARGE`, `WS_FILE_NAME_INVALID` as there), with origin `run` {run_id: `by`, tool: `agent_folder`}, then signals the workspace changed. No journal entry.

```gherkin
  Scenario: Two files of one name from an agent's own folder (WS-AF-1)
    Given a team workspace with a results folder
    When report.md is saved twice from an agent's own folder
    Then the results folder holds report.md and report (2).md
```

**Gaps:** None.

## Amendment 2026-12-18 — A burst of results refreshes the screens once (WS-TW-10, WS-TW-11) (user decision 2026-12-18: one agent save of 18 files sent 18 `workspace_changed`, each re-reading every screen of the workspace, and the screens' reads starved the database; Approved 2026-12-18)

> Additive to WS-TW-3; every other rule stays in force.

- **WS-TW-10 One `workspace_changed` per burst.** A results-folder change that WS-TW-3 records, removes or renames does not send `workspace_changed` at once. The first such change of a workspace starts a wait of 500 ms; further results-folder changes of that workspace within the wait send nothing of their own; when the wait ends, exactly one `workspace_changed` is sent for the workspace. A change after that starts a new wait. Every other change of the service keeps sending its `workspace_changed` at once.
- **WS-TW-11 A folder is not a result.** A `Created` or `Modified` change in a results folder whose path names a folder on disk records nothing and is not an error; the folder's files arrive as changes of their own and are recorded by WS-TW-3. Before this rule such a change failed with `FVER_PATH_INVALID` and was logged `background_failed` `result_change` `WS_FILES_FAILED`.

```gherkin
Scenario: WS-TW-10 a burst of results sends one workspace_changed
  Given a team workspace with a results folder
  When an agent saves 18 files into it within one second
  Then all 18 are recorded with the agent's run
  And exactly one workspace_changed is sent for the workspace
  And a file saved later sends one more

Scenario: WS-TW-11 a folder made in the results folder is not a result
  Given a team workspace with a results folder
  When the folder "parts" is made in it
  Then no result is recorded and no background failure is logged
  And a file saved in "parts" is recorded as "parts/one.md"
```

**Gaps:** None.

## Amendment 2026-12-28 — Functions shown in a workspace (WS-FN-1 to WS-FN-4) (decision 145; UX-A125; Approved)

> **Status:** Approved by the user 2026-12-28. derivedFromHld: 0.99.39 (decision 145). Additive. Counterparts: DatabaseMigrations.md DM-WS-1; ServiceApi.md SVC-FN-1, SVC-FN-2; OrdinDesktop.md DSK-FN-1, DSK-FN-2; ScreensModule.md SM-FN-1 to SM-FN-4.

- **WS-FN-1 The functions.** `WorkspaceFunction` = `Architecture | Minutes | Email | Telegram | Slack` (snake_case on the wire). A workspace shows a function when its row in `workspace_functions` has `shown = 1`; no row is off. Documents, Code, Agents, Workflows, Dashboards, Running now, Team activity, Knowledge and Memory are always shown and are not functions of this list.
- **WS-FN-2 Reading and writing.** `functions(workspace_id) -> Vec<WorkspaceFunction>` answers those that are shown, in the order of WS-FN-1. For a workspace that is still undecided (WS-FN-4) it answers every function but those the person has switched off. `set_function(workspace_id, function, on)` writes the row and sends `workspace_changed`. The value it already has changes nothing and sends nothing. Whether a function may be switched off is decided by the program (DSK-FN-2) before this call.
- **WS-FN-3 New workspaces.** A workspace that is created, or joined from a team, has no row, so all five are off.
- **WS-FN-4 The first value of workspaces that exist.** `undecided_functions()` answers the workspaces named in `workspace_functions_undecided` (DM-WS-1): those that existed when step 10 ran. `decide_functions(workspace_id, shown)` writes the rows that are not there yet, so a choice the person made first stays, and takes the workspace off that list, in one transaction, so it is decided once. The rows go with the workspace when it is deleted; a workspace in the Bin keeps them.

| Condition | Code | Retryable |
|---|---|---|
| The workspace is unknown | `WS_NOT_FOUND` | No |
| The workspace is archived or in the Bin, on `set_function` | `WS_NOT_ACTIVE` | No |
| The database cannot be read or written | `WS_DATASTORE_UNAVAILABLE`; nothing is stored | Yes |

```gherkin
Feature: Functions shown in a workspace (WS-FN-1 to WS-FN-4)
  Scenario: Happy path — one workspace only
    Given two workspaces with no function shown
    When Architecture is switched on in the first
    Then functions answers Architecture for the first and nothing for the second
  Scenario: Edge case — decided once
    Given a workspace that was decided with Minutes shown and is then switched to show nothing
    When the program starts again
    Then undecided_functions does not name it and it shows nothing
  Scenario: Error path — an archived workspace
    When a function is switched on in an archived workspace
    Then WS_NOT_ACTIVE is returned and no row is written
```

- **Security:** the list decides what is shown and which tools are offered; it gives no access. No agent tool changes it.
- **Observability:** `workspace.function_set { workspace_id, function, on }` at info.

**Gaps:** None.

## Amendment 2026-12-28 — Agents, Dashboards and Knowledge can be hidden (WS-FN-5) (decision 146; UX-A126)

> **Status:** Built at the user's request of 2026-12-28; for the user's approval with the test app. derivedFromHld: 0.99.40 (decisions 146, 148). Amends WS-FN-1 to WS-FN-4. Counterparts: DatabaseMigrations.md DM-WS-2; ServiceApi.md SVC-FN-3; OrdinDesktop.md DSK-FN-3; ScreensModule.md SM-FN-5.

- **WS-FN-5 Functions that start shown.** `WorkspaceFunction` = `Agents | Architecture | Dashboards | Minutes | Email | Telegram | Slack | Knowledge`, in this order. `Agents`, `Dashboards` and `Knowledge` start shown: with no row they are shown, in a new workspace and in one that existed before, and only a row with `shown = 0` hides them. The other five are as in WS-FN-1 to WS-FN-4. `decide_functions` writes no row for the three. `Knowledge` is the row that holds the wiki and the memory (ScreensModule.md SM-KG-1). Documents, Code, Workflows, Running now and Team activity stay outside the list.

| Condition | Code | Retryable |
|---|---|---|
| As WS-FN-1 to WS-FN-4 | as there | as there |

```gherkin
Feature: Functions that start shown (WS-FN-5)
  Scenario: Happy path — agents hidden, and shown again
    Given two new workspaces
    When Agents is hidden in the first
    Then the first shows Dashboards and Knowledge and the second shows all three
  Scenario: Edge case — a computer that had made its choices
    Given Minutes is shown and Architecture hidden
    When step 11 runs
    Then both choices are as they were, and Agents, Dashboards and Knowledge are shown
  Scenario: Error path — an archived workspace
    When Agents is hidden in an archived workspace
    Then WS_NOT_ACTIVE is returned and nothing is stored
```

**Gaps:** None.
