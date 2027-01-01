# SPEC: File Service

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved (user, January 2026; Phase 6 passed) · amended January 2026 (ADR-104; promoted to Approved by the user January 2026) · amended January 2026 (ADR-107; promoted to Approved by the user January 2026) · amended 2026-01-10 (as-built readings) · amended January 2026 (folder paths in their plain form on Windows; Approved by the user 2026-01-29) · amended 2026-02-28 (the Documents tree as groups, FS-GR-1 to FS-GR-3, ADR-130; Approved) · amended 2026-12-06 (ADR-132: a write claim refuses only while its run is alive, FS-LIVE-1 to FS-LIVE-6; Approved by the user 2026-12-06)
> **Mode:** greenfield
> **derivedFromHld:** 0.92.0
> **Crate:** `ordin-files` · **Build phase:** 4 · **Programs:** D P A
> **Dependencies:** Agent Folder Manager, Rules Engine, Journal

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
- [Amendment January 2026 — Moving a file (ADR-104)](#amendment-january-2026--moving-a-file-adr-104)
- [Amendment January 2026 — Folder paths in their plain form on Windows](#amendment-november-2026--folder-paths-in-their-plain-form-on-windows)

Line references: `02:N` is `docs/design/ordin-desktop/02-architecture.md` line N; `04:N`, `07:N`, `08:N`, `10:N`, `11:N` likewise; `09 ADR-0NN` is an ADR in `09-decisions.md`; `2C` is `docs/spec/ordin-desktop/phase-2c-shared-types-*.md`.

## Purpose

The File Service is the person's friendly access to the file system (02:719, 09 ADR-015). It keeps **places** — folders the person added with the system's folder picker or by dropping them, each workspace's own folder, agent folders (never listed), and the working-copy folders of SharePoint and Confluence links — and shows them by friendly name, never by path. It lists folders in pages for places of up to 100,000 files (A-21), previews the common kinds, keeps a **version** of every file a run changes, imports dropped files, moves removed files to the system's bin, **watches** places and keeps a local **index** of names and document text that answers search across a workspace within 1 s (A-22). It hands the per-workspace folder grants that the Workspace Service owns to the Agent Folder Manager and the Rules Engine (02:718). It records every **published copy** of an original and holds the person's own edits to Markdown documents until they go back (02:719, 09 ADR-048, ADR-069). In the agent profile it keeps the hosted agent's **work folder** in the datastore under one namespace per agent, with the bundle read-only, writes limited to the configured paths, and a duty's `STOP` and `escalation.md` protected from the agent (02:720, 09 ADR-098).

## Approach

One module owns every table about files: places, the file index (SQLite FTS5, SA-DB-01), versions with content-addressed copies under the application data root (04 *Data Lifecycle*, "File versions"), published copies, held edits and the agent-profile work folder. Watching uses the `notify` crate with a start-up rescan that compares size, modification time and hash against the index, so changes made while ordin was closed are found (D-8, *assumed here*: a watcher alone misses offline changes). The work folder keeps its file tree in `sqlx` tables. Rejected: one index database file per place (cross-workspace search would open up to 20 files per query and miss A-21's 1 s); reading files on demand for search (A-22 rejects it as too slow for 100,000 files).

## Shared Context

### Identifiers, time and paging (2C part 1 *Conventions*; SA-PAGE-01)

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// RFC 3339, UTC, millisecond precision, `Z` suffix (TS_NOT_RFC3339_MS_UTC on read).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(pub DateTime<Utc>);

// Each is a newtype over a UUIDv7 serialised as the 36-character lowercase string (ID_NOT_UUIDV7).
pub struct PlaceId(pub Uuid);           pub struct WorkspaceId(pub Uuid);
pub struct FolderGrantId(pub Uuid);     pub struct FileVersionId(pub Uuid);
pub struct PublishedCopyId(pub Uuid);   pub struct KnowledgePageId(pub Uuid);
pub struct ConfluenceLinkId(pub Uuid);  pub struct AgentInstanceId(pub Uuid);
pub struct CrewCharterId(pub Uuid);     pub struct RunId(pub Uuid);

/// SHA-256 as 64 lowercase hexadecimal characters (HASH_NOT_SHA256_HEX).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Sha256Hex(pub String);

// SA-PAGE-01 page form: `ordin_types::{Page, Cursor, PAGE_SIZE}` (2C domain, *Paging*), copied here.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Always serialised; `null` on the last page.
    pub next_cursor: Option<Cursor>,
}
/// Opaque: base64url of the JSON form of the last row's sort key; at most 1,024 characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cursor(String);
impl Cursor {
    pub fn encode<K: Serialize>(key: &K) -> Cursor;
    pub fn decode<K: serde::de::DeserializeOwned>(&self) -> Result<K, TypesError>;
}
pub const PAGE_SIZE: usize = 100;
```

### Domain types this component owns or reads (2C part 1, copied unchanged)

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Place {
    pub id: PlaceId,
    pub friendly_name: String,
    pub path: String,
    pub kind: PlaceKind,
    pub added_at: Timestamp,
}

/// 2C domain (amended under decision 80 with `WorkingCopy` and `CodingTaskWorktree`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind { PersonsFolder, WorkspaceFolder, AgentFolder, WorkingCopy, CodingTaskWorktree }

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderAccess { Read, ReadAndChange }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FileVersion {
    pub id: FileVersionId,
    pub place_id: PlaceId,
    pub path: String,
    pub version: u32,
    pub hash: Sha256Hex,
    pub origin: FileVersionOrigin,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileVersionOrigin {
    Person,
    Run { run_id: RunId, tool: String },
    ArtCraftEdit { app: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PublishedCopy {
    pub id: PublishedCopyId,
    pub original: CopyOriginal,
    pub destination: CopyDestination,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_item_id: Option<String>,
    pub format: CopyFormat,
    pub maker: CopyMaker,
    pub published_via: PublishedVia,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub followed_branch: Option<String>,
    pub keep_up_to_date: bool,
    pub audience: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_version_published: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destination_version_pushed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_updated_at: Option<Timestamp>,
    pub state: PublishedCopyState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CopyOriginal {
    PlaceFile { place_id: PlaceId, path: String },
    KnowledgePage { knowledge_page_id: KnowledgePageId },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CopyDestination {
    ConfluencePage { space: String, parent_page_id: String },
    ConfluenceAttachment { space: String, parent_page_id: String },
    SharepointFile { site: String, library: String, folder: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyFormat { Page, Word, Pdf, Slides, ExactFile }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CopyMaker { Ordin, WordCraft, PdfCraft, DeckCraft, None }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PublishedVia {
    ConfluenceLink { confluence_link_id: ConfluenceLinkId },
    PublishACopy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishedCopyState {
    ReadyToPublish, AwaitingApproval, Current, OutOfDate, Updating,
    ChangedAtDestination, Failed, NotKeptUpToDate, Removed,
}
```

Validation carried from 2C (the codes are 2C's): `Place.friendly_name` 1–120 chars → `PLACE_NAME_INVALID`; `Place.path` absolute, ≤ 4096 bytes, unique → `PLACE_PATH_INVALID`; `FileVersion.path` relative, ≤ 4096 bytes → `FVER_PATH_INVALID`; `(place_id, path, version)` unique, versions 1, 2, 3 … without gaps → `FVER_VERSION_GAP`; the latest version of a path is never pruned → `FVER_LATEST_PRUNE`; `PublishedCopy`: `exact_file` only with `confluence_attachment` or `sharepoint_file`, and `maker = none` → `PUB_FORMAT_MAKER_MISMATCH` (*amended January 2026 (user decision; Approved by the user January 2026)*: `sharepoint_file` added, 2C); `page` only with `confluence_page` → `PUB_FORMAT_DESTINATION_MISMATCH`; `followed_branch` only for a repository original → `PUB_BRANCH_UNEXPECTED` (checked from the row alone: a `KnowledgePage` original is never in a repository, so `followed_branch` on it is refused; on a `PlaceFile` it is accepted whatever the place's kind); `audience` 1–500 chars → `PUSH_AUDIENCE_GREW` (the growth rule and its code are the Push Service's, EH-D4); `failure_reason` present iff `state = failed`, ≤ 500 chars → `PUB_FAILURE_REASON_MISMATCH`.

`PublishedCopy` state machine (2C, owned here):

| From | Event | To |
|---|---|---|
| — | new file in a linked folder | ready_to_publish |
| — | **Publish a copy…** | awaiting_approval |
| ready_to_publish | person checks it | awaiting_approval |
| awaiting_approval | approved and pushed | current |
| awaiting_approval | approved and the push fails | failed |
| current | original gets a newer version | out_of_date |
| out_of_date | keep up to date on and change reached origin, or person approves | updating |
| updating | push succeeds | current |
| updating | push fails | failed |
| failed | **Try again** | updating |
| current, out_of_date | destination has a newer version than pushed | changed_at_destination |
| changed_at_destination | person brings change into original, or leaves it to be replaced | current |
| any non-removed | person turns updates off | not_kept_up_to_date |
| not_kept_up_to_date | person turns updates on | out_of_date |
| any non-removed | person removes it after the check | removed |

### Boundary interfaces of other components (each provider's current Public Interface; R3, R5, R6)

```rust
// ordin-journal (JournalAndArtefactStore.md *Datastore*, *Migration registry*, *Journal*, *Prune participants*)
#[derive(Clone)]
pub enum Datastore { Sqlite(sqlx::SqlitePool), Postgres(sqlx::PgPool) }
impl Datastore { pub fn sqlite(&self) -> Option<&sqlx::SqlitePool>; pub fn postgres(&self) -> Option<&sqlx::PgPool>; }
/// (version, description, SQL); versions 1, 2, 3, … within a module.
pub type MigrationStep = (i64, &'static str, &'static str);
pub struct ModuleMigrations {
    pub module: &'static str,
    pub sqlite: &'static [MigrationStep],
    pub postgres: &'static [MigrationStep],
}
/// Concrete type; consumers hold `Arc<ordin_journal::Journal>` (reconciliation row 41).
impl Journal {
    pub fn datastore(&self) -> &Datastore;
    pub async fn append_entry(&self, entry: NewJournalEntry) -> Result<JournalEntry, JournalError>;
    pub fn register_prune_participant(&self, participant: std::sync::Arc<dyn PruneParticipant>);
}
pub struct NewJournalEntry {
    pub kind: String,                 // ^[a-z][a-z0-9_]{0,63}$
    pub component: String,            // "files"
    pub run_id: Option<RunId>,
    pub crew_run_id: Option<CrewRunId>,
    pub workspace_id: Option<WorkspaceId>,
    pub summary: String,              // one plain sentence, 1–300 characters, never file content or a path
    pub data: serde_json::Value,      // at most 65,536 bytes serialised
}
#[async_trait::async_trait]
pub trait PruneParticipant: Send + Sync {
    fn module(&self) -> &'static str;
    async fn prune(&self, store: &Datastore, request: &PruneRequest) -> Result<u64, PruneFailure>;
}
pub struct PruneRequest { pub cutoff: Timestamp, pub runs_in_progress: Vec<RunId> }
pub struct PruneFailure { pub code: &'static str }
// `JournalError` is the Journal's enum; this component matches `Unavailable` and maps every variant
// to `FILE_DATASTORE_UNAVAILABLE` (retryable when `Unavailable`, permanent otherwise).

// ordin-rules (RulesEngine.md *The engine*); concrete type, held as `Arc<ordin_rules::RulesEngine>`
pub struct GrantedPlace { pub grantee: Grantee, pub place_id: PlaceId, pub root: std::path::PathBuf, pub access: FolderAccess }
impl RulesEngine {
    /// Called by: File Service, at start and on every grant change.
    pub fn replace_grants(&self, workspace_id: WorkspaceId, grants: Vec<GrantedPlace>);
    /// Whether a folder may never become a place (H.4, K.6).
    pub fn is_protected_location(&self, path: &std::path::Path) -> bool;
}

// ordin-agent-folders (AgentFolderManager.md); concrete type, held as `Arc<ordin_agent_folders::AgentFolderManager>`
#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceGrant { pub grant: FolderGrant, pub place_path: std::path::PathBuf, pub place_kind: PlaceKind }
impl AgentFolderManager {
    pub async fn set_workspace_grants(&self, workspace_id: WorkspaceId, grants: Vec<WorkspaceGrant>)
        -> Result<(), AfmError>;
}
// `AfmError` is the Agent Folder Manager's enum (`AFM_*` codes); `publish_grants` does not read its retry class (Internal Logic 3).
```

### Reconciliation assumptions

- **SA-RECON-01** The File Service reaches its tables through the Journal's `Datastore` (`journal.datastore()`), not a pool handed over by the program (decision D4, ruling R20); its migrations are the tuple form `pub fn migrations() -> ModuleMigrations` (R3).
- **SA-RECON-02** The Journal, Rules Engine and Agent Folder Manager are concrete types; the File Service calls their inherent methods (`append_entry`, `replace_grants`, `is_protected_location`, `set_workspace_grants`) and declares no trait of its own for them (reconciliation rows 41, 199–201, 600; R5, R6).
- **SA-RECON-03** History pruning reaches this module only through its `PruneParticipant`, which the program registers with `Journal::register_prune_participant` (reconciliation row O3).
- **SA-RECON-04** The Workspace Service owns `working_copy_items` and their states (R12); the File Service holds only the bytes and versions of working-copy places. The Push Service's `WorkingCopyStore` is implemented by the program over the Workspace Service and this component's `read_file`, `versions`, `read_version` and `restore_version` (decision D3).
- **SA-RECON-05** The File Service does not implement the MCP Front's `ToolProvider`; the Agent Loader wraps `WorkFolder` and registers it (2B-2 D4, R2). Tool names follow R9.
- **SA-RECON-06** In the agent profile the program implements the Rules Engine's `RulesHost` work-folder facts (`path_exists`, `path_contains`, `read_text`, `append_line`, `remove`) over `WorkFolder::operator_exists`, `operator_read`, `operator_write` and `operator_remove` (decision D3).
- **SA-RECON-07** Service API command names are this module's own list, adopted by the catalogue (R1). The File Service appends no Service API event: a tree-visible change is announced as `workspace_changed` by the Workspace Service, which calls every place-changing method here (reconciliation row 673). ServiceApi.md's `workspace_changed` emitter list no longer names the File Service (closing decision K3).
- **SA-RECON-08** The work-folder codes are `WF_*` (ADR-135); only ordin's workflow-file codes take `WFF_` (decision D8).
- **SA-RECON-09** `notify` is accepted as a named licence exception (decision D1); the other new libraries are accepted under decision D2.
- **SA-RECON-14** (*chosen here*) — Agent writes through a harness's own tools are attributed by claims opened before the call runs (Internal Logic 6a). The Hook Relay cannot depend on this crate (same build phase), so it holds the service behind its own `AgentWrites` trait, and the program joins the two.
- **SA-RECON-15** (*chosen here*) — A transaction here that reads and then writes begins with `BEGIN IMMEDIATE`. A deferred one that upgrades after another writer committed fails at once with `SQLITE_BUSY_SNAPSHOT`, whatever the busy timeout, which a write racing a scan saw as `FILE_DATASTORE_UNAVAILABLE`.

### Constants (chosen here unless cited)

| Constant | Value | Source |
|---|---|---|
| `MAX_PLACE_FILES` | 100,000 files per place indexed; files beyond are listed but not indexed | A-21 |
| `MAX_FOLDER_DEPTH` | 20 levels indexed and watched | A-21 |
| `PAGE_SIZE` | 100 rows | SA-PAGE-01 |
| `READ_LIMIT_BYTES` | 64 MiB for `read_file` and `read_version`; larger is refused | *assumed here*: bounds core memory per call |
| `PREVIEW_TEXT_BYTES` | first 256 KiB of a text or Markdown file | *assumed here* |
| `INDEX_TEXT_BYTES` | first 1 MiB of extracted text per file | *assumed here*: bounds the index at 100,000 files |
| `INDEX_MAX_SOURCE_BYTES` | files above 50 MiB are indexed by name only | *assumed here* |
| `WATCH_DEBOUNCE` | 500 ms per path | *assumed here* |
| `WATCH_RETRY_FIRST`, `WATCH_RETRY_LONGEST` | 1 s, doubling to at most 30 s, between two tries to record a change | *chosen here* (FS-WR-2) |
| `WATCH_RETRY_TRIES` | 20 more tries, about 8 minutes of pauses | *chosen here* (FS-WR-3) |
| `SNIPPET_CHARS` | 160 characters around the first match | *assumed here*; one line in the search dialog |
| `WF_MAX_FILE_BYTES` | 10,485,760 bytes | 07 *Scale* (agent profile) |
| `WF_MAX_PATH_CHARS` | 1,024 | |
| `WF_BUNDLE_DIR_PREFIXES` | `/.apm/`, `/knowledge/`, `/acceptance/`, `/brand/` | |
| `WF_BUNDLE_FILES` | `/AGENTS.md`, `/ordin-manifest.json`, `/ordin-declaration.yaml` | ADR-098 |
| `WF_NAMESPACE_PATTERN` | `^[A-Za-z0-9_@+:~-]{1,64}$` | |
| `INCOMING_REFUSED_EXTENSIONS` | `exe`, `msi`, `bat`, `cmd`, `com`, `scr`, `pif`, `ps1`, `vbs`, `vbe`, `js`, `jse`, `wsf`, `jar`, `app`, `dmg`, `pkg`, `sh`, `command`, `dll`, `so`, `dylib`, `lnk`, `docm`, `xlsm`, `pptm` | *assumed here*: the HLD names the check (02:399, 09:1576) without its rules |

### Libraries (1A, 05, and B7 contract D-11)

`sqlx` 0.9.0 (SA-DB-01, SQLite with FTS5; PostgreSQL for the work folder in the scaled shape), `tokio`, `serde`, `serde_json`, `sha2`, `base64`, `thiserror`, `tracing` (SA-OBS-01), `uuid` 1.28.0 (SA-ID-01). Accepted under decisions D1 and D2 (05 rows): `notify` 8.2.0 (CC0-1.0, named licence exception, D1), `trash` 5.2.9 (MIT), `pulldown-cmark` 0.13.4 (MIT), `zip` 9.0.5 (MIT), `quick-xml` 0.42.0 (MIT), `lopdf` 0.46.0 (MIT).

## Public Interface

Error prefix: `FILE_` for this component's own codes; the 2C validation codes above; `WF_` for the work folder (SA-ERR-01).

### Construction and registration

```rust
pub struct FileServiceDeps {
    /// The datastore is `journal.datastore()` (SA-RECON-01).
    pub journal: std::sync::Arc<ordin_journal::Journal>,
    pub rules: std::sync::Arc<ordin_rules::RulesEngine>,
    pub agent_folders: std::sync::Arc<ordin_agent_folders::AgentFolderManager>,
    /// The application data root (ADR-072); versions live under `<root>/versions/`.
    pub data_root: std::path::PathBuf,
}

pub struct FileService { /* private */ }

impl FileService {
    /// This module's migrations: `ModuleMigrations { module: "files", sqlite: &[(1, …), (2, …)], postgres: &[(1, …)] }`.
    /// The program passes the value to `MigrationRegistry::register` before start (R3).
    pub fn migrations() -> ModuleMigrations;
    pub async fn new(deps: FileServiceDeps) -> Result<std::sync::Arc<FileService>, FileError>;
    /// Starts the watcher task and the start-up rescan of every watched place. Returns at once.
    pub async fn start(self: &std::sync::Arc<Self>) -> Result<(), FileError>;
    /// Flushes pending index writes and stops the watcher (SA-XC-13).
    pub async fn shutdown(&self);
}
```

### Places

```rust
pub struct AddPlace { pub path: std::path::PathBuf, pub friendly_name: Option<String>, pub kind: PlaceKind }

impl FileService {
    pub async fn add_place(&self, req: AddPlace) -> Result<Place, FileError>;
    pub async fn rename_place(&self, place_id: PlaceId, friendly_name: String) -> Result<Place, FileError>;
    /// Deletes the row and its index, versions bookkeeping stays (see Internal Logic 3); never touches the folder.
    pub async fn remove_place(&self, place_id: PlaceId) -> Result<(), FileError>;
    pub async fn place(&self, place_id: PlaceId) -> Result<Place, FileError>;
    /// Places in `ids`, in the given order; an unknown id is skipped. Agent folders are never returned
    /// unless `include_hidden` is true (02:722: "Agent folders are places too but are never listed").
    pub async fn places(&self, ids: &[PlaceId], include_hidden: bool) -> Result<Vec<Place>, FileError>;
    /// The place holding an absolute path, and the path relative to it (deepest place root wins).
    /// Used by the Craft Toolkit to record a tool's output file as a version; `None` when no place holds it.
    pub async fn locate(&self, absolute: &std::path::Path) -> Result<Option<(PlaceId, String)>, FileError>;
    /// Hands the grants of one workspace to the Agent Folder Manager and the Rules Engine (B7 contract D-7).
    pub async fn publish_grants(&self, workspace_id: WorkspaceId, grants: Vec<FolderGrant>) -> Result<(), FileError>;
}
```

### Listing, reading, previews

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FolderSort { NameAsc, NameDesc, KindAsc, ChangedDesc, ChangedAsc, ChangedByAsc }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FileEntry {
    pub place_id: PlaceId,
    /// Relative to the place, `/`-separated; a folder ends with `/`.
    pub path: String,
    pub name: String,
    pub is_folder: bool,
    /// Lower-case extension without the dot; empty for a folder or no extension.
    pub kind: String,
    pub size_bytes: u64,
    pub changed_at: Timestamp,
    /// "Ordin", an agent instance's display name supplied by the writer, "you", or the
    /// origin's author recorded by `set_attribution`; absent when unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub changed_by: Option<String>,
    pub has_versions: bool,
}

#[derive(Debug, Clone)]
pub struct FileBytes { pub place_id: PlaceId, pub path: String, pub bytes: Vec<u8>, pub hash: Sha256Hex, pub media_type: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Preview {
    /// The WebView draws it from the bytes (png, jpeg, gif, webp, svg as an image, never as markup).
    Image { media_type: String, bytes_b64: String },
    /// The screens draw it with pdf.js, page by page (amended January 2026 (user decision; Approved by the user January 2026); ScreensModule.md SM-PDF-1).
    Pdf { bytes_b64: String },
    /// Plain text or Markdown, the first PREVIEW_TEXT_BYTES; `truncated` when longer.
    Text { text: String, markdown: bool, truncated: bool },
    /// A platform thumbnail (macOS Quick Look); PNG.
    Thumbnail { png_b64: String },
    /// No preview for this kind on this platform; the screens show the kind's icon.
    None,
}

impl FileService {
    pub async fn list_folder(&self, place_id: PlaceId, folder: &str, sort: FolderSort,
                             cursor: Option<Cursor>) -> Result<Page<FileEntry>, FileError>;
    pub async fn read_file(&self, place_id: PlaceId, path: &str) -> Result<FileBytes, FileError>;
    pub async fn preview(&self, place_id: PlaceId, path: &str) -> Result<Preview, FileError>;
    /// Records who changed a file at its origin, for the "changed by" column (working-copy places).
    pub async fn set_attribution(&self, place_id: PlaceId, path: &str, changed_by: String) -> Result<(), FileError>;
}
```

### Versions, writes, import, bin

```rust
pub struct WriteVersion {
    pub place_id: PlaceId,
    pub path: String,
    pub bytes: Vec<u8>,
    pub origin: FileVersionOrigin,
    /// When present, the write is refused if the file's current hash differs (optimistic check).
    pub expected_hash: Option<Sha256Hex>,
}

impl FileService {
    pub async fn write_version(&self, w: WriteVersion) -> Result<FileVersion, FileError>;
    /// Writes bytes read from an origin into a `working_copy` place (the Workspace Service's reads,
    /// ADR-029). No version row and no PlaceChange: fetching is nobody's change. Returns the hash.
    pub async fn store_fetched(&self, place_id: PlaceId, path: &str, bytes: Vec<u8>,
                               changed_by: Option<String>, changed_at: Timestamp) -> Result<Sha256Hex, FileError>;
    pub async fn versions(&self, place_id: PlaceId, path: &str) -> Result<Vec<FileVersion>, FileError>;
    pub async fn read_version(&self, version_id: FileVersionId) -> Result<FileBytes, FileError>;
    /// Writes an earlier version's bytes back as a new version with origin Person.
    pub async fn restore_version(&self, version_id: FileVersionId) -> Result<FileVersion, FileError>;
    /// Copies dropped files into a place folder; returns the new entries in drop order.
    pub async fn import_files(&self, place_id: PlaceId, folder: &str, sources: Vec<std::path::PathBuf>)
        -> Result<Vec<FileEntry>, FileError>;
    /// The latest version row of a path; `None` when the path has no version history.
    /// Called by: Knowledge Service (freshness of a knowledge page's source).
    pub async fn current_version(&self, place_id: PlaceId, path: &str) -> Result<Option<FileVersion>, FileError>;
    /// Keeps the file's bytes as a version, then moves the file to the system bin (Internal Logic 7.2).
    /// The ticket undoes it through `restore_from_bin`. Called by: Service API `files.move_to_bin`, Knowledge Service.
    pub async fn move_to_bin(&self, place_id: PlaceId, path: &str) -> Result<BinTicket, FileError>;
    /// Writes the kept bytes back at the ticket's path as a new version with origin Person (Internal Logic 7.3).
    /// Called by: Knowledge Service (undo of a removed knowledge page), Service API `files.restore_from_bin`.
    pub async fn restore_from_bin(&self, ticket: &BinTicket) -> Result<FileVersion, FileError>;
    /// Deletes version copies older than `before`, keeping the latest version of every path (04 *Data Lifecycle*).
    /// Called by this crate's `PruneParticipant` (below) with the Journal's cut-off (A-08, D3).
    pub async fn prune_versions(&self, before: Timestamp) -> Result<PruneReport, FileError>;
    /// The Journal's prune participant for module "files" (D3; JournalAndArtefactStore `PruneParticipant`).
    /// The program passes it to `Journal::register_prune_participant` at start.
    pub fn prune_participant(self: &std::sync::Arc<Self>) -> std::sync::Arc<dyn ordin_journal::PruneParticipant>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PruneReport { pub versions_removed: u64, pub bytes_freed: u64 }

/// Undo record of one `move_to_bin`; the bytes are the version `file_version_id` in the version store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct BinTicket { pub place_id: PlaceId, pub path: String, pub file_version_id: FileVersionId }
```

### Watching, changes, search

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PlaceChange {
    pub place_id: PlaceId,
    pub path: String,
    pub change: PlaceChangeKind,
    pub observed_at: Timestamp,
    /// True when the change is a write this service made for a run, a Craft output or a restore;
    /// false for the person's own edits, in ordin or in another app.
    pub by_ordin: bool,
    /// The version recorded for this change (Internal Logic 5.5 and 6.7); absent when the path has no
    /// version history and none was written. Added for the Knowledge Service (reconciliation row 362).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u32>,
    /// The origin of that version; absent exactly when `version` is absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<FileVersionOrigin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlaceChangeKind { Created, Modified, Removed, Renamed { from: String } }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchResults { pub hits: Vec<SearchHit>, pub coverage: IndexCoverage }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SearchHit {
    pub place_id: PlaceId,
    pub path: String,
    pub name_match: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    pub changed_at: Timestamp,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct IndexCoverage { pub indexed: u64, pub total: u64 }

impl FileService {
    pub async fn watch(&self, place_ids: &[PlaceId]) -> Result<(), FileError>;
    pub async fn unwatch(&self, place_ids: &[PlaceId]);
    pub fn subscribe_changes(&self) -> tokio::sync::broadcast::Receiver<PlaceChange>;
    /// `query` 1–200 chars; `limit` 1–200. Name matches first, then text matches by FTS5 rank.
    pub async fn search(&self, place_ids: &[PlaceId], query: &str, limit: u32) -> Result<SearchResults, FileError>;
    pub async fn coverage(&self, place_ids: &[PlaceId]) -> Result<IndexCoverage, FileError>;
}
```

### Published copies and held edits

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HeldEdit {
    pub place_id: PlaceId,
    pub path: String,
    pub file_version_id: FileVersionId,
    pub saved_at: Timestamp,
}

impl FileService {
    /// Inserts, or replaces the row with the same id; checks the 2C rules and the state transition.
    pub async fn record_published_copy(&self, c: PublishedCopy) -> Result<PublishedCopy, FileError>;
    pub async fn set_published_copy_state(&self, id: PublishedCopyId, state: PublishedCopyState,
                                          failure_reason: Option<String>) -> Result<PublishedCopy, FileError>;
    pub async fn published_copy(&self, id: PublishedCopyId) -> Result<PublishedCopy, FileError>;
    pub async fn published_copies_of(&self, original: &CopyOriginal) -> Result<Vec<PublishedCopy>, FileError>;
    pub async fn published_copies_via_link(&self, link: ConfluenceLinkId) -> Result<Vec<PublishedCopy>, FileError>;
    /// The person's Save on a Markdown document (ADR-048): a new version with origin Person, held until it goes back.
    pub async fn save_person_edit(&self, place_id: PlaceId, path: &str, bytes: Vec<u8>) -> Result<FileVersion, FileError>;
    pub async fn held_edits(&self, place_ids: &[PlaceId]) -> Result<Vec<HeldEdit>, FileError>;
    pub async fn mark_edit_sent(&self, place_id: PlaceId, path: &str) -> Result<(), FileError>;
}
```

### Incoming files and grant-checked reads

```rust
/// Result of `save_incoming`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SavedFile {
    pub place_id: PlaceId,
    /// Relative to the place; the file name, numbered " (2)", " (3)" … when the name is taken.
    pub path: String,
    /// True when the safety check found hidden text (Internal Logic 11.3); the file is saved and the
    /// caller reports it as for documents (02:404).
    pub hidden_content_found: bool,
}

impl FileService {
    /// Runs the incoming-file safety check (Internal Logic 11), then writes a new file in `place_id`,
    /// which must be a place of kind `workspace_folder` (the workspace's own folder, which the caller reads
    /// from `Workspace.own_folder_place_id`). Never overwrites: a taken name gets a number.
    /// Called by: Mail Service (`email_save_attachment`), Telegram Service (`telegram_save_file`),
    /// Channel Gateway (files received in chat).
    pub async fn save_incoming(&self, place_id: PlaceId, file_name: &str, bytes: Vec<u8>,
                               origin_note: &str) -> Result<SavedFile, FileError>;
    /// Reads one file for an agent instance, only when the workspace's last published grants give that
    /// instance a grant on `place_id` (Internal Logic 12). `max_bytes` ≤ `READ_LIMIT_BYTES`.
    /// Called by: the program's `PlaceFiles` implementation for the Sandbox, Mail Service, Telegram Service.
    pub async fn read_for_agent(&self, agent_instance_id: AgentInstanceId, workspace_id: WorkspaceId,
                                place_id: PlaceId, relative_path: &str, max_bytes: u64) -> Result<Vec<u8>, FileError>;
    /// "<friendly name> › <folder> › <file>" for the person (Mail's `place_display_path`); no absolute path.
    pub async fn display_path(&self, place_id: PlaceId, path: &str) -> Result<String, FileError>;
}
```

A person's own read (Mail's `read_for_person`) is `read_file` followed by the caller's size test; no separate method is added.

### Work folder (agent profile only; ADR-098)

```rust
pub struct WorkFolderConfig {
    /// `^[A-Za-z0-9_@+:~-]{1,64}$`; the agent configuration's work namespace, else the package name.
    pub namespace: String,
    /// The obtained release's bundle folder on local disk (read-only).
    pub bundle_dir: std::path::PathBuf,
    /// None: every work-folder path writable; Some(empty): none writable (step 4).
    pub writable_paths: Option<Vec<String>>,
    /// `<duty folder>STOP` and `<duty folder>escalation.md` of each declared duty.
    pub protected_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct WorkFileEntry { pub path: String, pub size_bytes: u64, pub modified_at: Timestamp, pub bundle: bool }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GrepMatch { pub path: String, pub line: u32, pub text: String }

/// What the agent's file tools call (the Agent Loader wraps it as the `files` tool provider and
/// registers it with the MCP Front; see *Agent file tools*).
/// Every method returns `Ok` with data, or `Err(AgentRefusal)` whose text is given to the model verbatim.
pub struct WorkFolder { /* private */ }

impl WorkFolder {
    pub fn new(datastore: Datastore, config: WorkFolderConfig) -> Result<WorkFolder, FileError>;
    pub async fn ls(&self, path: &str) -> Result<Vec<WorkFileEntry>, AgentRefusal>;
    pub async fn read(&self, path: &str, offset: u32, limit: u32) -> Result<String, AgentRefusal>;
    pub async fn write(&self, path: &str, content: &str) -> Result<(), AgentRefusal>;
    pub async fn edit(&self, path: &str, old: &str, new: &str, replace_all: bool) -> Result<u32, AgentRefusal>;
    pub async fn delete(&self, path: &str) -> Result<(), AgentRefusal>;
    pub async fn glob(&self, pattern: &str, path: Option<&str>) -> Result<Vec<String>, AgentRefusal>;
    pub async fn grep(&self, pattern: &str, path: Option<&str>, max_count: Option<u32>) -> Result<Vec<GrepMatch>, AgentRefusal>;
    // Operator routes (no writable-path or protected-path test)
    pub async fn operator_list(&self, prefix: &str, cursor: Option<Cursor>) -> Result<Page<WorkFileEntry>, FileError>;
    pub async fn operator_read(&self, path: &str) -> Result<Vec<u8>, FileError>;
    pub async fn operator_write(&self, path: &str, content: Vec<u8>) -> Result<(), FileError>;
    pub async fn operator_remove(&self, path: &str) -> Result<(), FileError>;
    /// True when a work-folder file exists at the path (bundle paths → `WF_BUNDLE_PATH`). Called by: Caller API.
    pub async fn operator_exists(&self, path: &str) -> Result<bool, FileError>;
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct AgentRefusal(pub String);

/// Equals the constant `WF_MAX_FILE_BYTES`. Called by: Caller API.
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;
/// The work-folder path rule of Internal Logic 10.2; `Err(FileError::WorkFolder("WF_INVALID_PATH"))`.
/// Called by: Caller API, and every `WorkFolder` method.
pub fn normalise_path(path: &str) -> Result<String, FileError>;
/// True for a normalised path in `WF_BUNDLE_FILES` or under a `WF_BUNDLE_DIR_PREFIXES` entry. Called by: Caller API.
pub fn is_bundle_path(normalised: &str) -> bool;
```

### Agent write claims (FU-073; SA-RECON-14)

```rust
pub enum AgentWriteTarget { File(PathBuf), Anywhere }

impl FileService {
    /// Called through the Hook Relay's `AgentWrites`, before an allowed call runs. `None`: nothing to settle.
    pub async fn open_agent_write(&self, run_id: RunId, tool: &str, target: AgentWriteTarget)
        -> Result<Option<String>, FileError>;
    /// After the call.
    pub async fn settle_agent_write(&self, claim: &str) -> Result<(), FileError>;
    /// When the run's session closes.
    pub async fn agent_run_ended(&self, run_id: RunId) -> Result<(), FileError>;
    /// Called by: Confluence Adapter.
    pub async fn agent_write_open(&self, place_id: PlaceId, path: &str) -> Result<bool, FileError>;
    /// Called by: Confluence Adapter, after a first push: a file with no versions keeps these bytes as version 1, origin Person.
    pub async fn keep_published_version(&self, place_id: PlaceId, path: &str, bytes: Vec<u8>)
        -> Result<(), FileError>;
}
```

### Agent file tools (agent profile only; reconciliation row 360, R2, R9)

The File Service does not implement the MCP Front's `ToolProvider`: it has no dependency edge to the MCP Front, which sits in the same build phase (2B-2 D4). The **Agent Loader** wraps a `WorkFolder` built with `WorkFolder::new` as the provider (`provider_id` "files", one server `files`) and registers it. This table is the File Service's contract for that wrapper: tool names, arguments, the `WorkFolder` method each one calls, and the `plain` sentence.

| Tool (server `files`) | Arguments | `WorkFolder` method | `plain` |
|---|---|---|---|
| `ls` | `{ "path": string }` | `ls` | "Listed files in the work folder" |
| `read_file` | `{ "path": string, "offset": u32?, "limit": u32? }` | `read` | "Read a file in the work folder" |
| `write_file` | `{ "path": string, "content": string }` | `write` | "Wrote a file in the work folder" |
| `edit_file` | `{ "path": string, "old": string, "new": string, "replace_all": bool? }` | `edit` | "Changed a file in the work folder" |
| `delete_file` | `{ "path": string }` | `delete` | "Removed a file from the work folder" |
| `glob` | `{ "pattern": string, "path": string? }` | `glob` | "Looked for files by name in the work folder" |
| `grep` | `{ "pattern": string, "path": string?, "max_count": u32? }` | `grep` | "Searched text in the work folder" |

Every tool is `sandbox_callable = false`; the names fit the MCP Front pattern (R9). An `Err(AgentRefusal(text))` becomes `ToolFailure { code: "FILE_AGENT_REFUSED", message: text, retryable: false }`, the text verbatim. Called by: Agent Loader (step L-16).

### Errors

```rust
#[derive(Debug, Clone, thiserror::Error)]
pub enum FileError {
    #[error("FILE_PLACE_NOT_FOUND")] PlaceNotFound,
    #[error("FILE_NOT_FOUND")] NotFound,
    #[error("FILE_PROTECTED_LOCATION")] ProtectedLocation,
    #[error("FILE_FOLDER_UNREADABLE")] FolderUnreadable,
    #[error("FILE_PLACE_EXISTS")] PlaceExists { existing: PlaceId },
    #[error("FILE_PATH_ESCAPES_PLACE")] PathEscapesPlace,
    #[error("FILE_TOO_LARGE")] TooLarge { limit_bytes: u64 },
    #[error("FILE_CHANGED_MEANWHILE")] ChangedMeanwhile { current: Sha256Hex },
    #[error("FILE_WRITE_FAILED")] WriteFailed,
    #[error("FILE_BIN_UNAVAILABLE")] BinUnavailable,
    #[error("FILE_VERSION_NOT_FOUND")] VersionNotFound,
    #[error("FILE_VERSION_COPY_MISSING")] VersionCopyMissing,
    #[error("FILE_COPY_NOT_FOUND")] CopyNotFound,
    #[error("FILE_COPY_TRANSITION_INVALID")] CopyTransitionInvalid { from: PublishedCopyState, to: PublishedCopyState },
    #[error("FILE_QUERY_INVALID")] QueryInvalid,
    #[error("FILE_GRANT_HANDOFF_FAILED")] GrantHandoffFailed,
    #[error("FILE_WATCH_FAILED")] WatchFailed,
    #[error("FILE_DATASTORE_UNAVAILABLE")] DatastoreUnavailable,
    #[error("FILE_NOT_GRANTED")] NotGranted,
    #[error("FILE_INCOMING_REFUSED")] IncomingRefused { reason: String },
    #[error("FILE_RESTORE_TARGET_EXISTS")] RestoreTargetExists,
    /// A 2C validation code (PLACE_*, FVER_*, PUB_*), carried as its string.
    #[error("{0}")] Invalid(&'static str),
    /// Work folder (codes).
    #[error("{0}")] WorkFolder(&'static str),
}
impl FileError { pub fn code(&self) -> &'static str; pub fn retryable(&self) -> bool; }
```

### Service API commands (*chosen here*; `ordin-service-api`, SA-API-01)

| Command | Input | Result |
|---|---|---|
| `files.add_place` | `{ "path": string (from the system folder picker), "friendly_name": string? }` | `Place` |
| `files.rename_place` | `{ "place_id", "friendly_name" }` | `Place` |
| `files.list_folder` | `{ "place_id", "folder": string, "sort": FolderSort, "cursor": string? }` | `Page<FileEntry>` |
| `files.preview` | `{ "place_id", "path" }` | `Preview` |
| `files.versions` | `{ "place_id", "path" }` | `Vec<FileVersion>` |
| `files.restore_version` | `{ "file_version_id" }` | `FileVersion` |
| `files.import` | `{ "place_id", "folder", "sources": [string] }` (dropped paths) | `Vec<FileEntry>` |
| `files.move_to_bin` | `{ "place_id", "path" }` | `BinTicket` |
| `files.restore_from_bin` | `{ "ticket": BinTicket }` | `FileVersion` |
| `files.download` | `{ "place_id", "path" }` | `{ "name": string, "media_type": string, "bytes_b64": string }` (over `read_file`; the desktop's **Save a copy** writes it) |
| `files.save_edit` | `{ "place_id", "path", "text": string }` | `FileVersion` |
| `files.published_copies` | `{ "original": CopyOriginal }` | `Vec<PublishedCopy>` |
| `files.search` | `{ "place_ids": [PlaceId], "query", "limit" }` | `SearchResults` |

These names are the catalogue's names (R1: the catalogue adopts each module's command list). Callers: the Service API catalogue; the screens through it.

The screens never pass a typed path except `files.add_place` and `files.import`, whose paths come from the system folder picker or a drop event (02:722 "A path is never typed").

### Callers of the public interface (reconciliation §3)

| Item | Called by |
|---|---|
| `add_place`, `rename_place`, `remove_place`, `places`, `watch`, `unwatch`, `publish_grants`, `store_fetched`, `held_edits` | Workspace Service |
| `place` | Craft Toolkit, Project Service, Push Service |
| `read_file` | Craft Toolkit, Project Service, Knowledge Service, Confluence Adapter, Push Service, Home and Search (version check), Ordin Host (immediate-start `PlaceFile` input), Telegram Service, Mail Service |
| `write_version` | Craft Toolkit, Project Service, Knowledge Service, Workspace Service |
| `locate` | Craft Toolkit |
| `list_folder` | Confluence Adapter |
| `add_place` (kind `coding_task_worktree`), `remove_place`, `watch`, `unwatch`, `coverage`, `subscribe_changes` | Project Service |
| `subscribe_changes` (`PlaceChange`) | Push Service (originals saved, ADR-069), Home and Search, Knowledge Service, Project Service, Workspace Service; the desktop and personal-server programs, which forward each event to `MemoryService::source_changed` (OrdinDesktop.md, OrdinServer.md *Program-side implementations and calls*) |
| `current_version` | Knowledge Service, Push Service |
| `move_to_bin`, `restore_from_bin` | Knowledge Service |
| `record_published_copy`, `set_published_copy_state` | Push Service, Confluence Adapter (linked-folder copies) |
| `published_copy`, `published_copies_of`, `read_version`, `save_person_edit`, `mark_edit_sent` | Push Service |
| `published_copies_via_link` | Confluence Adapter |
| `versions` | Confluence Adapter (linked-folder sync), Push Service (reading an original at a version) |
| `read_file`, `versions`, `read_version`, `restore_version` (working-copy places) | the desktop and personal-server programs' `WorkingCopyStore` for the Push Service (`content`: `read_file`, or `versions` then `read_version` for a `local_version`; `restore_version`: `versions` then `restore_version`) |
| `search`, `coverage` | Home and Search |
| `save_incoming` | Mail Service, Telegram Service |
| `read_for_agent`, `display_path` | program (`PlaceFiles` for the Sandbox), Mail Service, Telegram Service |
| `WorkFolder` operator methods, `normalise_path`, `is_bundle_path`, `MAX_FILE_BYTES` | Caller API |
| `WorkFolder::new` and its agent methods (the *Agent file tools* table) | Agent Loader |
| `prune_participant` | program (registers it with the Journal) |

### Example

```rust
let place = files.add_place(AddPlace {
    path: "/Users/asha/Documents/Supplier quotes".into(), friendly_name: None, kind: PlaceKind::PersonsFolder,
}).await?;
// Place { id: 0192a0f2-2222-7333-8444-555566667777, friendly_name: "Supplier quotes",
//         path: "/Users/asha/Documents/Supplier quotes", kind: PersonsFolder, added_at: 2026-01-10T09:12:04.511Z }

let page = files.list_folder(place.id, "Q3/", FolderSort::ChangedDesc, None).await?;
// Page { items: [FileEntry { path: "Q3/Kestrel quote.pdf", name: "Kestrel quote.pdf", is_folder: false,
//         kind: "pdf", size_bytes: 184320, changed_at: 2026-01-10T16:40:00.000Z, changed_by: Some("you"),
//         has_versions: false }, …], next_cursor: None }

let v = files.write_version(WriteVersion {
    place_id: place.id, path: "Q3/summary.md".into(), bytes: b"# Q3 summary\n".to_vec(),
    origin: FileVersionOrigin::Run { run_id, tool: "write_file".into() }, expected_hash: None,
}).await?;
// FileVersion { version: 2, origin: Run { .. }, .. }   (version 1 is the person's file as it was before)

let r = files.search(&[place.id], "Kestrel day rate", 20).await?;
// SearchResults { hits: [SearchHit { path: "Q3/Kestrel quote.pdf", name_match: true,
//   snippet: Some("…day rate of £640 for senior consultants…"), .. }], coverage: { indexed: 41200, total: 58000 } }
```

`files.list_folder` over the Service API:

```json
{"api_version":{"major":1,"minor":0},"request_id":"0192a1c0-0d1e-7f20-8a31-425364758697","command":"files.list_folder",
 "backend":"0192a1b4-5c6d-7e8f-9a0b-1c2d3e4f5a6b",
 "input":{"place_id":"0192a0f2-2222-7333-8444-555566667777","folder":"Q3/","sort":"changed_desc","cursor":null}}
```

## Internal Logic

### 1. Start-up

1. `migrations()` returns module `files` with SQLite steps 1 (places, file index, versions, published copies, held edits), 2 (work folder) and 3 (agent write claims), and PostgreSQL step 1 (work folder, the only table of the scaled shape). The program registers the value; `MigrationRegistry::apply` runs it (SA-XC-07). Every "Journal `<kind>`" below is `journal.append_entry(NewJournalEntry { kind, component: "files", workspace_id, run_id, summary, data })` with a summary that names no path and no content; a `JournalError` from it is logged and does not fail the operation that already completed.
2. `new` checks `<data_root>/versions/` exists, creating it with mode `0700` on macOS and Linux; failure → `FILE_WRITE_FAILED` (permanent; the program stops with Diagnostics).
3. `start` loads the watched set from `places` rows with `watched = 1`, starts one `notify::RecommendedWatcher` per place root (recursive, depth ≤ `MAX_FOLDER_DEPTH` enforced on events), and spawns the start-up rescan task (step 5.3) for each. A place root that no longer exists is logged `place_missing` (fields `place_id`) and left unwatched; it is not removed.

### 2. Adding, renaming and removing places

1. `add_place`: canonicalise `path` (resolve symbolic links); refuse when not absolute or > 4096 bytes (`PLACE_PATH_INVALID`).
2. Unless `kind` is `coding_task_worktree` or `working_copy`, call `rules.is_protected_location(path)`; true → `FILE_PROTECTED_LOCATION` (words, 11 §5.6: "This folder belongs to the system and can't be added."). A `coding_task_worktree` place is exempt from this check, because every worktree lies under the application data root (ProjectService.md `WORKTREE_ROOT`) and the check would refuse it. The Project Service is the only caller of that kind, and it requires the path to lie under the data root before it calls `add_place` (ProjectService.md, `CODE_WORKTREE_OUTSIDE_ROOT`). A `working_copy` place is exempt on the same terms: every working copy lies under the application data root (WorkspaceService.md `WORKING_COPY_ROOT`) and the Workspace Service is the only caller that adds that kind.
3. Check that the folder exists and its entries can be read by the person's account (`std::fs::read_dir`); failure → `FILE_FOLDER_UNREADABLE` (sequence *Add a folder*, error posture: "the person is told plainly, and the place is not added").
4. A row with the same canonical path exists → `FILE_PLACE_EXISTS { existing }`; callers treat it as success and reuse the existing place (a place may belong to several workspaces, 04:65).
5. `friendly_name` defaults to the folder's last path segment; trimmed, 1–120 chars, no control characters → else `PLACE_NAME_INVALID`.
6. Insert the row (UUIDv7 id), `watched = 0`. Journal `place_added` with `place_id`, `kind` (no path in the journal entry data shown to agents; the path is stored in the row only).
7. `kind = agent_folder` and `kind = coding_task_worktree` rows are hidden: `places(.., include_hidden = false)` and every Service API listing skip them.
8. `rename_place`: validate as step 5; update; journal `place_renamed`.
9. `locate(absolute)`: canonicalise; find the place rows whose `path` is a prefix of it at a path-segment boundary; choose the longest; return its id and the relative `/`-separated remainder (normalised as step 4.1). No match → `None`.
10. `remove_place`: unwatch; delete the place's `file_index` and `file_index_fts` rows and its `held_edits`; keep `file_versions` rows until pruned (they hold the journal's history); delete the `places` row. The folder on disk is never touched (04:57). Removing a place that holds an original with published copies is allowed; those copies' rows are left unchanged, and the Push Service reports such an original as unreadable when it next updates them. Journal `place_removed`.

### 3. Grant hand-off (`publish_grants`, D-7)

1. For each grant, read the place row; a grant whose place no longer exists is dropped and logged `grant_place_missing`.
2. Build `WorkspaceGrant { grant, place_path, place_kind }` for the Agent Folder Manager and `GrantedPlace { grantee: grant.grantee, place_id, root: place_path, access: grant.access }` for the Rules Engine.
3. Call `agent_folders.set_workspace_grants(workspace_id, workspace_grants)`, then `rules.replace_grants(workspace_id, granted_places)`. The Rules Engine call is made even when the first call fails, so enforcement is never more permissive than the stored grants; an `AfmError` from the first call returns `FILE_GRANT_HANDOFF_FAILED`, retryable whatever the `AfmError` (`FileError::GrantHandoffFailed` has no field for the class).
4. Journal `grants_published` with `workspace_id` and the count.

### 4. Listing, reading, previews

1. Every relative path argument is normalised: `/`-separated, no leading `/`, no `..` segment, no NUL, ≤ 4096 bytes; the joined absolute path, after resolving symbolic links, must lie under the place root → else `FILE_PATH_ESCAPES_PLACE`.
2. `list_folder` reads from `file_index` for indexed places (keyset query on the sort key, `LIMIT 101`; the 101st row only sets `next_cursor`), so the first page of a 100,000-file place answers from SQLite, not the disk (A-21). For a place whose index is still being built (`index_state != 'ready'`), it reads the folder from disk with `read_dir`, sorts in memory by the sort key and pages the same way.
3. The cursor is `Cursor::encode(&(sort_key_value, path))`, ≤ 1,024 chars; `Cursor::decode` failing → `SRV_BAD_CURSOR` (SA-PAGE-01).
4. `read_file`: size > `READ_LIMIT_BYTES` → `FILE_TOO_LARGE`; missing → `FILE_NOT_FOUND`. The hash is computed while reading. `media_type` from the extension table of the File Service (`png` → `image/png`, … *chosen here*, the IANA type for each extension the index knows; unknown → `application/octet-stream`).
5. `preview`: images (`png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`) ≤ 20 MiB → `Image`; `pdf` ≤ 64 MiB → `Pdf`; text-like kinds (`txt`, `md`, `markdown`, `csv`, `json`, `yaml`, `yml`, `toml`, `xml`, `log`, source files the index lists as text) → `Text` with the first `PREVIEW_TEXT_BYTES` decoded as UTF-8 with replacement; office kinds (`docx`, `xlsx`, `pptx`, `doc`, `xls`, `ppt`, `odt`, `ods`, `odp`, `rtf`) → on macOS run `/usr/bin/qlmanage -t -s 1024 -o <tmp> <file>` with a 10 s limit and return `Thumbnail`; on Windows and Linux, and when `qlmanage` fails, → `None` *(assumed here: 02:724 "where the platform offers a preview"; a Windows shell-thumbnail call needs a new library)*. An SVG is returned as image bytes and the WebView draws it in an `<img>`, never inline (ADR-028).

### 5. Watching and the index

1. `watch(place_ids)`: set `watched = 1`, start a watcher on each root, enqueue a full rescan when `index_state` is `none`. `unwatch`: stop watchers, set `watched = 0`; the index is kept for search until the place is removed.
2. Watcher events are debounced per path for `WATCH_DEBOUNCE`, then for each path: `stat` it; if gone → delete its index row and emit `PlaceChange::Removed`; if new or `(size, mtime)` differ from the index → hash it, update the row, re-extract text (step 5.4), and emit `Created` or `Modified`. A rename pair from the watcher emits `Renamed { from }`. Paths deeper than `MAX_FOLDER_DEPTH` and files beyond `MAX_PLACE_FILES` in a place are skipped and counted in `index_skipped`.
3. Start-up rescan (and the first index build): walk the place breadth-first; for each file compare `(size, mtime)` with the index; on difference hash and update as in step 2, emitting `PlaceChange` with `observed_at` = now. Index rows whose file is gone emit `Removed`. Progress (`indexed`, `total`) is kept in `places.index_indexed` and `places.index_total` for `coverage`. The walk yields to other tasks every 500 files.
4. Text extraction for the index, by kind: text-like kinds as UTF-8 with replacement; `md`/`markdown` through `pulldown-cmark`, keeping text events only; `docx`, `pptx`, `xlsx` by reading `word/document.xml`, `ppt/slides/slide*.xml`, `xl/sharedStrings.xml` from the archive (`zip`) and keeping text nodes (`quick-xml`); `pdf` through `lopdf`, the text of every page; other kinds and files above `INDEX_MAX_SOURCE_BYTES`: name only. Extracted text is cut at `INDEX_TEXT_BYTES`. Extraction runs on a blocking thread with a 30 s limit per file *(assumed here)*; a failure or timeout indexes the name only and logs `index_extract_failed` (fields `place_id`, `kind`, `error_class`; never the path's content).
5. Every changed path whose file has version history and whose new hash differs from the latest version's hash gets a new `file_versions` row with origin `Person`, or `Run` under a claim (Internal Logic 6a), unless the change was made by this service within the last 2 s for the same hash (`by_ordin` writes are recorded in step 6, not here).
6. `PlaceChange.by_ordin` is true when the path and hash match a write this service made in step 6.4 within the last 10 s (an in-memory map of recent writes, *chosen here*); otherwise false. `PlaceChange.version` and `.origin` carry the version row written for the change (step 5.5 or step 6.7, the recent-writes map holding the version written by step 6); both are absent when no row was written. Subscribers: the Push Service (a person's new version of a local original, ADR-069), the Confluence Adapter's linked-folder sync, Home and Search (changed marks), the Knowledge Service (freshness), the Project Service (the engineer's edits), the Workspace Service (working-copy item states).
7. The broadcast channel holds 4,096 changes *(chosen here)*; a lagging subscriber receives `RecvError::Lagged` and must re-read state through queries.

### 6. Writing versions (`write_version`)

1. Normalise the path (step 4.1). `bytes.len() > READ_LIMIT_BYTES` → `FILE_TOO_LARGE`.
2. When the place is not of kind `persons_folder`, `workspace_folder`, `working_copy` or `coding_task_worktree` → `FILE_PROTECTED_LOCATION` (agent folders are written by their sessions directly, not through this service).
3. Read the current file, if any, and its hash. `expected_hash` present and different → `FILE_CHANGED_MEANWHILE { current }` (retryable after re-read).
4. Baseline: when the file exists and has no `file_versions` row, store its current bytes as version 1 with origin `Person`, so every file a run changes keeps its earlier content (ADR-015).
5. Store the new bytes' copy at `<data_root>/versions/<hash[0..2]>/<hash>` if not already present (write to a temporary file in the same folder, `fsync`, rename).
6. Write the file in the place atomically: temporary file in the same folder, `fsync`, rename over the target; record the path and hash in the recent-writes map (step 5.6). Failure → `FILE_WRITE_FAILED` (retryable), and the version row is not inserted.
7. Insert `file_versions` with `version = max(version) + 1` in one transaction with the `file_index` update; a unique violation (concurrent writer) retries once from step 3.
8. Journal `file_version_written` with `place_id`, `version`, `origin.kind`, `run_id` when present (no content, no path text beyond the place-relative path).
9. `restore_version`: read the version's copy (missing → `FILE_VERSION_COPY_MISSING`), then step 1–8 with origin `Person`.
10. `store_fetched`: the place must be of kind `working_copy` (else `FILE_PROTECTED_LOCATION`); normalise the path; write atomically as step 6.6 but record the path in a *fetched-writes* map instead of the recent-writes map, so the watcher event that follows is dropped and no `PlaceChange` is broadcast; when the path already has version history, store the fetched bytes as a new version with origin `Person` and the origin author kept in `file_index.changed_by` (the origin's new version is a version of the document); update `file_index` (`changed_at` = the origin's `changed_at`, `changed_by`) and its text. Journal nothing (the Workspace Service journals the read).

### 6a. Who wrote a file (`open_agent_write`, `settle_agent_write`, `agent_run_ended`, `agent_write_open`)

SA-RECON-14. A harness's own file tools write straight to the disk, and the watcher cannot tell that from a person's save. The Hook Relay therefore tells this service what a call may write before the call runs (HookRelay.md SA-RECON-05), and a call that cannot be recorded does not run. Table `agent_write_claims` holds the claims, so they survive a crash.

1. `open_agent_write(run_id, tool, target)`: `File(path)` → canonicalise the path. A path holding `..`, because it names one file lexically and another through a symbolic link and a harness may take either, or one that cannot be canonicalised, a dangling link among them, is treated as `Anywhere`. Otherwise one row for every place holding the path, since places can nest and each one's watcher sees the file, all under one claim id, which is returned; in no place → `Ok(None)`. `Anywhere` (a shell, a package's server, an unknown built-in tool, a relative path, and on Claude Code an MCP Front tool, which the hook cannot tell from a package's: this errs safe) → one row with no place per run, `Ok(None)`. It covers every place, because neither a shell nor a package server is confined to the places granted, and it lasts until the run ends, because a shell can leave a background process writing.
2. A change to a path under a claim, seen by step 5.2, 5.3 or 6a.3, is recorded as `Run { run_id, tool }` with `changed_by = "Ordin"`, `by_ordin = true`, journal `file_version_written`. The claim is read before the file and again after, so a claim opened during the read covers those bytes. A path claim also gives a file with no history its version 1. A wide claim records a change only to a file with history: otherwise a build would keep a copy of its every output. While a wide claim is open a person's own edit is therefore recorded as the run's: it goes to a card, which is the safe way to be wrong. A path comparison ignores case on macOS and Windows.
3. `settle_agent_write(claim)` after the call, whether or not it succeeded: reads the file in each place as step 5.2 does, and deletes the rows. On an error the rows stay.
4. `agent_run_ended(run_id)`: settles the run's path claims, then rescans every place, watched or not (step 5.3). A wide claim closes only for the places a rescan really covered; a place whose folder is missing, or that a stopping service did not finish, keeps a row of its own with no path, so its changes go to a card. A file beyond `MAX_PLACE_FILES` or `MAX_FOLDER_DEPTH` is not in the walk and does not stop a place counting as covered: it has no version for its change, which step 5.2.2 of the Confluence Adapter sends to a card. On an error the rows stay. A claim a resumed session used during the rescan stays.
5. `start` gathers the rows the last process left before anything can open: path claims settle, and wide ones close by step 4.
6. `agent_write_open(place_id, path)`: whether a claim covers the path. The Confluence Adapter holds automatic pushes on it.
7. `prune_versions` keeps, for a path with a copy not `removed`, the version holding `original_version_published` and every later one, or all of them when none holds it, because step 5.2.2 of the Confluence Adapter reads them to find an agent's work.

Limits of the claims, each accepted or open for the user. A process a shell started that outlives its run writes as the person. A new file a shell wrote keeps no version, so it reaches Confluence as a new item on a card that neither names an agent nor shows the file. A change that restores a file's size and modification time is not seen by a rescan until something else changes it, and a claim closed in that state leaves the bytes to be recorded as a person's next save.

### 7. Import and bin

1. `import_files`: for each source, refuse a protected location (rules) with `FILE_PROTECTED_LOCATION`. A dropped folder becomes a place through the Workspace Service, so this method accepts files only and refuses a folder source with `FILE_QUERY_INVALID`. Copy each file into `place/folder/` under its name; an existing name gets " (2)", " (3)" … before the extension. The copy is `Created` with `by_ordin = false` (the person dropped it). Journal `files_imported` with the count.
2. `move_to_bin`: normalise the path (step 4.1); missing → `FILE_NOT_FOUND`. Keep the file's current bytes as a version (steps 6.4–6.5 and 6.7 with origin `Person`; when the latest version already holds the same hash, reuse it). Then call `trash::delete(path)`; failure (no bin on the platform, permission) → `FILE_BIN_UNAVAILABLE` and nothing is deleted. Return `BinTicket { place_id, path, file_version_id }`. The application never deletes a file in a place permanently (02:725). Journal `file_binned` with `place_id`, `file_version_id`.
3. `restore_from_bin(ticket)`: the place must exist (`FILE_PLACE_NOT_FOUND`); a file now at `ticket.path` → `FILE_RESTORE_TARGET_EXISTS` (nothing overwritten); read the version copy (missing → `FILE_VERSION_COPY_MISSING`); write it with steps 6.1–6.8 and origin `Person`. The item in the system bin is left there (the `trash` crate restores only on Windows and Linux, so one rule serves all three systems). Journal `file_restored` with `place_id`, `file_version_id`.

### 8. Search

1. `query`: trimmed, 1–200 chars, else `FILE_QUERY_INVALID`. The FTS5 query is built from the words of `query`, each quoted as a string token with `*` appended to the last (prefix match); no FTS5 syntax from the person reaches the engine.
2. Name matches: `file_index.name LIKE '%' || ? || '%'` over `place_id IN (…)`, ordered by `changed_at DESC`, up to `limit`.
3. Text matches: `file_index_fts MATCH ?` joined to `file_index` with `place_id IN (…)`, ordered by `bm25(file_index_fts)`, up to `limit` minus name matches; `snippet(file_index_fts, 2, '', '', '…', 24)` (column 2 is `body`; 0 and 1 are the unindexed `place_id` and `path`) cut to `SNIPPET_CHARS`.
4. Return name matches then text matches, de-duplicated by `(place_id, path)`, with `coverage` summed over the places.

### 9. Published copies and held edits

1. `record_published_copy`: validate the 2C rules; for an existing id, check the transition against the state table (else `FILE_COPY_TRANSITION_INVALID`); a new id has no earlier state, so it may start in any state; upsert; journal `published_copy_recorded` with `id`, `state`.
2. `set_published_copy_state`: same transition check; `failure_reason` required iff `failed`; `last_updated_at = now` when the new state is `current`.
3. `published_copies_of` and `published_copies_via_link` read by indexed columns `original_key` and `confluence_link_id`.
4. `save_person_edit`: `write_version` with origin `Person`, then upsert `held_edits(place_id, path, file_version_id, saved_at)`. A held edit is listed until `mark_edit_sent` deletes it (the Push Service calls it after the push). For a place of kind `persons_folder` or `workspace_folder` the saved file is the origin itself, so no held edit is recorded and the `PlaceChange` (by_ordin = false) is what the Push Service uses for copies (ADR-069 "a new version saved there by the person").

### 10. Work folder (agent profile)

Steps 1–26 below carry these mappings:

1. `new`: `namespace` must match `WF_NAMESPACE_PATTERN` → else `WF_INVALID_NAMESPACE`; `bundle_dir` must be a folder → else `FILE_FOLDER_UNREADABLE`; each writable path is normalised and must not be a bundle path → `FileError::WorkFolder("WF_INVALID_PATH")`.
2. Path rules: `normalise_path` refuses a path that does not start with `/`, holds NUL, a `..` segment or `~`, or exceeds 1,024 chars; collapses `//` and `.`. Bundle path: in `WF_BUNDLE_FILES`, or under a `WF_BUNDLE_DIR_PREFIXES` entry, or equal to one without its trailing `/`. A path refused here, in any tool → `Error: <path> is not a valid work-folder path`.
3. Reads (`ls`, `read`, `glob`, `grep`): a bundle path is served from `bundle_dir` (read-only file access, `read` with `offset` and `limit` in lines, default limit 2,000); any other path from `work_folder_files`. `ls("/")` joins the bundle's bundle paths and the work folder's top level, sorted by path. `glob` uses shell-style patterns (`*`, `?`, `**`) implemented in this crate; `grep` matches a Rust `regex` (linear time, as ADR-098 item 4) line by line, `max_count` default 100. Refusals: `read` of a path ending in `/` → `Error: <path> is a folder`; no such file → `Error: <path> does not exist`; content that is not UTF-8 text → `Error: <path> is not a text file`; a pattern that does not parse → `Error: the pattern is not valid` (`glob`), `Error: the pattern is not a valid regular expression` (`grep`).
4. Writes (`write`, `edit`, `delete`), first failing test wins: bundle path → `Error: <path> is read-only (bundle path)`; `delete` of `/` → `Error: / cannot be deleted`; `delete` of a protected path or a folder holding one → `Error: <path> cannot be removed by the agent; a person removes <protected> with the operator's remove command`; not writable → `Error: <path> is outside the writable paths of this agent`; content above `WF_MAX_FILE_BYTES` → `Error: <path> exceeds the limit of 10485760 bytes`. `write` of a path ending in `/` → `Error: <path> is a folder`; `delete` of a path with no file or folder → `Error: <path> does not exist`. `edit` applies the tests above without the size, reads the file with the refusals of step 3, then: empty `old` → `Error: the text to replace in <path> is empty`; `old` absent → `Error: the text to replace was not found in <path>`; `old` found `<n>` times, more than once, with `replace_all` false → `Error: the text to replace occurs <n> times in <path>; give more of the surrounding text or set replace_all`; and the size test is applied to the changed text. Writing `STOP` or `escalation.md` is allowed; only their removal is refused.
5. Storage errors → `Error: the work folder cannot be reached`, log `work_folder_unreachable` (fields `operation`, `error_class`).
6. Text content is stored as UTF-8 with `encoding = 'utf-8'`; bytes that are not UTF-8 (operator writes) as base64 with `encoding = 'base64'`.
7. Operator methods: no writable-path or protected-path test; a bundle path → `WF_BUNDLE_PATH`; missing → `WF_NOT_FOUND`; too large → `WF_TOO_LARGE`; storage error → `WF_STORE_UNAVAILABLE`; `operator_list` pages by path with `PAGE_SIZE`.
8. A successful `write` returns `Ok(())` and reports nothing further. The run's ledger flag `changed_work_folder` (step 18) is the Rules Engine's: it sets the flag when it allows a write tool.

### 11. Incoming-file safety check and `save_incoming`

1. `file_name`: take the last path segment, trim, refuse empty, NUL, control characters, `/`, `\`, a leading `.`, or more than 255 bytes → `FILE_INCOMING_REFUSED { reason: "The file's name can't be used." }`. `bytes.len() > READ_LIMIT_BYTES` → `FILE_TOO_LARGE`. The place must be of kind `workspace_folder` → else `FILE_PROTECTED_LOCATION`.
2. Refuse (`FILE_INCOMING_REFUSED`, nothing written) when the lower-case extension is in `INCOMING_REFUSED_EXTENSIONS`, or the first bytes are a program header (`MZ`; `0x7F 'E' 'L' 'F'`; Mach-O `FE ED FA CE`, `FE ED FA CF`, `CE FA ED FE`, `CF FA ED FE`, `CA FE BA BE`), reason "This file can run as a program, so ordin didn't save it."; or the file is an Office archive holding `vbaProject.bin` (read with `zip`), reason "This document holds macros, so ordin didn't save it.".
3. Hidden text: for text-like kinds, Markdown and the Office kinds of step 5.4, extract text as step 5.4 and set `hidden_content_found` when it holds a zero-width character (U+200B–U+200D, U+2060, U+FEFF) or a Unicode tag character (U+E0000–U+E007F). The file is still saved.
4. Choose the name: when `<name>` exists in the place root, try `<stem> (2).<ext>`, `(3)` … up to `(999)`, else `FILE_WRITE_FAILED`.
5. Write with steps 6.1–6.8, origin `Person` (the person is the receiver; `origin_note` is kept in the journal entry, not in the version). Journal `file_received` with `place_id`, `path`, `bytes`, `hidden_content_found`, `origin_note` (at most 200 characters).

### 12. Grant-checked reads (`read_for_agent`, `display_path`)

1. `publish_grants` (section 3) also replaces the in-memory map `granted: HashMap<WorkspaceId, Vec<WorkspaceGrant>>` with the grants it handed on. The Workspace Service publishes every workspace's grants at its start, so the map is complete once the Workspace Service has started; before that every `read_for_agent` returns `FILE_NOT_GRANTED`.
2. `read_for_agent`: a grant in `granted[workspace_id]` with `grantee = Grantee::AgentInstance { agent_instance_id }` and `place_id` equal must exist → else `FILE_NOT_GRANTED`. Normalise the path (step 4.1); `max_bytes` above `READ_LIMIT_BYTES` is lowered to it; file larger than `max_bytes` → `FILE_TOO_LARGE`; missing → `FILE_NOT_FOUND`. Return the bytes. Nothing is journalled here (the tool call is journalled by the MCP Front).
3. `display_path`: the place's `friendly_name`, then each folder segment and the file name, joined with " › ".

### 13. Agent file tools (served through the Agent Loader)

1. The Agent Loader builds the `WorkFolder` with `WorkFolderConfig { namespace, bundle_dir, writable_paths, protected_paths }` and the agent datastore; `WorkFolder::new`'s error is returned to it unchanged.
2. Each tool of the *Agent file tools* table calls exactly its `WorkFolder` method with the arguments named there; `read_file` defaults `offset` 0 and `limit` 2,000 lines; `edit_file` defaults `replace_all` false; `grep` defaults `max_count` 100.
3. A refusal text from Internal Logic 10.2–10.5 is given to the model verbatim as `FILE_AGENT_REFUSED`.

### 14. Prune participant

1. `prune_participant().module()` is `"files"`; the program passes it to `journal.register_prune_participant` at start. `prune(store, request)` calls `prune_versions(request.cutoff)` and returns `versions_removed`; a `FileError` becomes `PruneFailure` with its code. Version rows are not linked to runs in progress beyond the latest version per path, which is always kept, so `runs_in_progress` needs no test here.

## Data Model

SQLite (desktop, personal server, agent single shape). Migration 1:

```sql
CREATE TABLE places (
    id              TEXT PRIMARY KEY,                 -- UUIDv7
    friendly_name   TEXT NOT NULL CHECK (length(friendly_name) BETWEEN 1 AND 120),
    path            TEXT NOT NULL UNIQUE CHECK (length(path) BETWEEN 1 AND 4096),
    kind            TEXT NOT NULL CHECK (kind IN ('persons_folder','workspace_folder','agent_folder',
                                                  'working_copy','coding_task_worktree')),
    added_at        TEXT NOT NULL,
    watched         INTEGER NOT NULL DEFAULT 0 CHECK (watched IN (0,1)),
    index_state     TEXT NOT NULL DEFAULT 'none' CHECK (index_state IN ('none','building','ready')),
    index_indexed   INTEGER NOT NULL DEFAULT 0,
    index_total     INTEGER NOT NULL DEFAULT 0,
    index_skipped   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE file_index (
    place_id    TEXT NOT NULL REFERENCES places(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,                        -- relative, '/'-separated; folders end with '/'
    parent      TEXT NOT NULL,                        -- the folder part, '' for the root
    name        TEXT NOT NULL,
    is_folder   INTEGER NOT NULL CHECK (is_folder IN (0,1)),
    kind        TEXT NOT NULL,
    size_bytes  INTEGER NOT NULL,
    mtime_ns    INTEGER NOT NULL,
    hash        TEXT,                                 -- NULL for folders
    changed_at  TEXT NOT NULL,
    changed_by  TEXT,
    text_state  TEXT NOT NULL DEFAULT 'pending' CHECK (text_state IN ('pending','text','name_only')),
    PRIMARY KEY (place_id, path)
);
CREATE INDEX file_index_parent_name    ON file_index (place_id, parent, name);
CREATE INDEX file_index_parent_changed ON file_index (place_id, parent, changed_at);
CREATE INDEX file_index_name           ON file_index (name);

CREATE VIRTUAL TABLE file_index_fts USING fts5 (
    place_id UNINDEXED, path UNINDEXED, body,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE file_versions (
    id          TEXT PRIMARY KEY,
    place_id    TEXT NOT NULL,                        -- no FK: versions outlive a removed place until pruned
    path        TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 4096),
    version     INTEGER NOT NULL CHECK (version >= 1),
    hash        TEXT NOT NULL CHECK (length(hash) = 64),
    origin      TEXT NOT NULL,                        -- JSON FileVersionOrigin
    created_at  TEXT NOT NULL,
    UNIQUE (place_id, path, version)
);
CREATE INDEX file_versions_created ON file_versions (created_at);
CREATE INDEX file_versions_hash    ON file_versions (hash);

CREATE TABLE published_copies (
    id                          TEXT PRIMARY KEY,
    original                    TEXT NOT NULL,        -- JSON CopyOriginal
    original_key                TEXT NOT NULL,        -- 'place:<place_id>:<path>' or 'page:<knowledge_page_id>'
    destination                 TEXT NOT NULL,        -- JSON CopyDestination
    destination_item_id         TEXT,
    format                      TEXT NOT NULL CHECK (format IN ('page','word','pdf','slides','exact_file')),
    maker                       TEXT NOT NULL CHECK (maker IN ('ordin','word_craft','pdf_craft','deck_craft','none')),
    published_via               TEXT NOT NULL,        -- JSON PublishedVia
    confluence_link_id          TEXT,                 -- set when published_via is confluence_link
    followed_branch             TEXT,
    keep_up_to_date             INTEGER NOT NULL CHECK (keep_up_to_date IN (0,1)),
    audience                    TEXT NOT NULL CHECK (length(audience) BETWEEN 1 AND 500),
    original_version_published  TEXT,
    destination_version_pushed  TEXT,
    last_updated_at             TEXT,
    state                       TEXT NOT NULL CHECK (state IN ('ready_to_publish','awaiting_approval','current',
                                   'out_of_date','updating','changed_at_destination','failed',
                                   'not_kept_up_to_date','removed')),
    failure_reason              TEXT CHECK (failure_reason IS NULL OR length(failure_reason) <= 500),
    CHECK ((state = 'failed') = (failure_reason IS NOT NULL))
);
CREATE INDEX published_copies_original ON published_copies (original_key);
CREATE INDEX published_copies_link     ON published_copies (confluence_link_id);

CREATE TABLE held_edits (
    place_id         TEXT NOT NULL,
    path             TEXT NOT NULL,
    file_version_id  TEXT NOT NULL REFERENCES file_versions(id),
    saved_at         TEXT NOT NULL,
    PRIMARY KEY (place_id, path)
);
```

`maker` values: serde writes `CopyMaker::WordCraft` as `word_craft` under `rename_all = "snake_case"`; the CHECK lists exactly those strings.

Migration 2 (work folder). SQLite:

```sql
CREATE TABLE work_folder_files (
    namespace    TEXT NOT NULL,
    path         TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 1024),
    content      TEXT NOT NULL,
    encoding     TEXT NOT NULL CHECK (encoding IN ('utf-8','base64')),
    size_bytes   INTEGER NOT NULL CHECK (size_bytes <= 10485760),
    created_at   TEXT NOT NULL,
    modified_at  TEXT NOT NULL,
    PRIMARY KEY (namespace, path)
);
```

PostgreSQL (agent profile, scaled shape — the only table this module keeps there):

```sql
CREATE TABLE work_folder_files (
    namespace    TEXT NOT NULL,
    path         TEXT NOT NULL CHECK (char_length(path) BETWEEN 1 AND 1024),
    content      TEXT NOT NULL,
    encoding     TEXT NOT NULL CHECK (encoding IN ('utf-8','base64')),
    size_bytes   BIGINT NOT NULL CHECK (size_bytes <= 10485760),
    created_at   TIMESTAMPTZ NOT NULL,
    modified_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (namespace, path)
);
CREATE INDEX work_folder_files_prefix ON work_folder_files (namespace, path text_pattern_ops);
```

Rollback: both migrations only create tables; rollback is the backup copy of the SQLite file (SA-XC-07). In the scaled shape a release that drops the table is never shipped within one minor line (ADR-098 item 5). Removing a place deletes its index rows only; files on disk are never deleted by any statement of this module.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Place id unknown | `Err(permanent)` | `FILE_PLACE_NOT_FOUND` | `{"error":"That folder is no longer in ordin.","code":"FILE_PLACE_NOT_FOUND","action":null}` |
| File missing at the path | `Err(permanent)` | `FILE_NOT_FOUND` | `{"error":"That document is no longer there.","code":"FILE_NOT_FOUND","action":null}` |
| Folder is a protected system location | `Err(permanent)` | `FILE_PROTECTED_LOCATION` | `{"error":"This folder belongs to the system and can't be added.","code":"FILE_PROTECTED_LOCATION","action":null}` |
| Folder cannot be read by the person's account, or `WorkFolderConfig.bundle_dir` is not a folder | `Err(permanent)` | `FILE_FOLDER_UNREADABLE` | `{"error":"ordin can't open this folder with your account.","code":"FILE_FOLDER_UNREADABLE","action":null}` |
| Folder already a place | `Err(permanent)`; callers reuse `existing` | `FILE_PLACE_EXISTS` | `{"error":"This folder is already in ordin.","code":"FILE_PLACE_EXISTS","action":null}` |
| Friendly name empty, too long or with control characters | `Err(permanent)` | `PLACE_NAME_INVALID` | `{"error":"Give the folder a name of up to 120 characters.","code":"PLACE_NAME_INVALID","action":null}` |
| Path not absolute or over 4096 bytes | `Err(permanent)` | `PLACE_PATH_INVALID` | `{"error":"ordin can't use that folder.","code":"PLACE_PATH_INVALID","action":null}` |
| Relative path escapes its place (`..`, link outside) | `Err(permanent)` | `FILE_PATH_ESCAPES_PLACE` | `{"error":"That document isn't in this folder.","code":"FILE_PATH_ESCAPES_PLACE","action":null}` |
| Read or write above 64 MiB | `Err(permanent)` | `FILE_TOO_LARGE` | `{"error":"This document is too large to open in ordin.","code":"FILE_TOO_LARGE","action":null}` |
| `expected_hash` differs from the file on disk | `Err(retryable)` | `FILE_CHANGED_MEANWHILE` | `{"error":"This document changed while ordin was working on it.","code":"FILE_CHANGED_MEANWHILE","action":"try_again"}` |
| Disk write or rename fails | `Err(retryable)` | `FILE_WRITE_FAILED` | `{"error":"ordin couldn't save the document.","code":"FILE_WRITE_FAILED","action":"try_again"}` |
| Version number gap or concurrent insert after one retry | `Err(retryable)` | `FVER_VERSION_GAP` | `{"error":"ordin couldn't save the document.","code":"FVER_VERSION_GAP","action":"try_again"}` |
| Prune would remove a path's latest version | `Err(permanent)` (defect guard) | `FVER_LATEST_PRUNE` | — (internal; never reaches the person) |
| System bin unavailable | `Err(permanent)` | `FILE_BIN_UNAVAILABLE` | `{"error":"This computer's Bin isn't available, so nothing was moved.","code":"FILE_BIN_UNAVAILABLE","action":null}` |
| Version id unknown | `Err(permanent)` | `FILE_VERSION_NOT_FOUND` | `{"error":"That version is no longer kept.","code":"FILE_VERSION_NOT_FOUND","action":null}` |
| Version copy file missing under the data root | `Err(permanent)` | `FILE_VERSION_COPY_MISSING` | `{"error":"That version is no longer kept.","code":"FILE_VERSION_COPY_MISSING"}` |
| Published copy id unknown | `Err(permanent)` | `FILE_COPY_NOT_FOUND` | `{"error":"That copy is no longer listed.","code":"FILE_COPY_NOT_FOUND","action":null}` |
| Published copy state change not in the state table | `Err(permanent)` (caller defect) | `FILE_COPY_TRANSITION_INVALID` | — (internal) |
| Published copy fields break a 2C rule | `Err(permanent)` | `PUB_FORMAT_MAKER_MISMATCH`, `PUB_FORMAT_DESTINATION_MISMATCH`, `PUB_BRANCH_UNEXPECTED`, `PUB_AUDIENCE_INVALID`, `PUB_FAILURE_REASON_MISMATCH` | — (internal; the Push Service builds rows) |
| Search query empty or over 200 chars; folder given to `import_files` | `Err(permanent)` | `FILE_QUERY_INVALID` | `{"error":"Type what to look for.","code":"FILE_QUERY_INVALID","action":null}` |
| Malformed cursor | `Err(permanent)` | `SRV_BAD_CURSOR` | `{"error":"ordin couldn't load more of this list.","code":"SRV_BAD_CURSOR","action":"try_again"}` |
| Agent Folder Manager refused the grants (`AfmError`) | `Err(retryable)` | `FILE_GRANT_HANDOFF_FAILED` | — (internal; the Workspace Service retries) |
| Watcher cannot be started on a place | `Err(retryable)` | `FILE_WATCH_FAILED` | — (logged; search still answers from the last index) |
| Agent instance has no grant on the place (`read_for_agent`) | `Err(permanent)` | `FILE_NOT_GRANTED` | `{"error":"This agent hasn't been given that folder.","code":"FILE_NOT_GRANTED","action":null}` |
| Incoming file fails the safety check | `Err(permanent)` | `FILE_INCOMING_REFUSED` | `{"error":"<reason sentence of Internal Logic 11>","code":"FILE_INCOMING_REFUSED","action":null}` |
| A file already exists where a binned file would be restored | `Err(permanent)` | `FILE_RESTORE_TARGET_EXISTS` | `{"error":"A document with that name is already there, so nothing was put back.","code":"FILE_RESTORE_TARGET_EXISTS","action":null}` |
| Agent file tool refused by the work folder | tool failure | `FILE_AGENT_REFUSED` | the refusal text of Internal Logic 10.4–10.5, verbatim |
| Datastore unreachable | `Err(retryable)` | `FILE_DATASTORE_UNAVAILABLE` | `{"error":"ordin couldn't reach its own records.","code":"FILE_DATASTORE_UNAVAILABLE","action":"try_again"}` |
| Work folder: invalid path (operator) | 400 | `WF_INVALID_PATH` | `{"error":"a work-folder path starts with / and holds no .. segment","code":"WF_INVALID_PATH"}` |
| Work folder: bundle path to operator method | 400 | `WF_BUNDLE_PATH` | `{"error":"a bundle path is not part of the work folder","code":"WF_BUNDLE_PATH"}` |
| Work folder: no file (operator) | 404 | `WF_NOT_FOUND` | `{"error":"no file exists at this path","code":"WF_NOT_FOUND"}` |
| Work folder: above 10,485,760 bytes (operator) | 413 | `WF_TOO_LARGE` | `{"error":"a work-folder file holds at most 10485760 bytes","code":"WF_TOO_LARGE"}` |
| Work folder: store unreachable (operator) | 503 | `WF_STORE_UNAVAILABLE` | `{"error":"the work folder cannot be reached","code":"WF_STORE_UNAVAILABLE"}` |
| Work folder: namespace does not match its pattern | exit 1 at load | `WF_INVALID_NAMESPACE` | `error[WF_INVALID_NAMESPACE]: the work namespace holds 1 to 64 of the characters A-Z a-z 0-9 _ @ + : ~ - (work-namespace)` |
| Work folder: agent write refused (bundle, writable paths, protected, size, store) | tool result with `is_error` | none | `Error: /AGENTS.md is read-only (bundle path)` (texts of Internal Logic 10.2–10.5) |

Status for HTTP surfaces is the Caller API operator-route status (SA-ENV-02); Service API refusals reply with `kind: "error"` and status 200 on the Remote API (LW-4). The sentences are this component's proposals for the Phase 4 error registry; "This folder belongs to the system and can't be added." is quoted from 11 §5.6.

## Acceptance Criteria (Gherkin)

```gherkin
Feature: File Service

  Scenario: Happy path — add a place and list its first page
    Given the folder "/Users/asha/Documents/Supplier quotes" holds 250 files
    When add_place is called with that path and kind persons_folder
    Then a Place named "Supplier quotes" is returned and journalled as place_added
    And list_folder with sort name_asc returns 100 entries and a next_cursor
    And the third page returns 50 entries and next_cursor null

  Scenario: Error path — a protected system location is refused
    Given the Rules Engine reports "/System" as protected
    When add_place is called with "/System"
    Then it fails with FILE_PROTECTED_LOCATION and no place row exists

  Scenario: Error path — an unreadable folder is refused
    Given a folder the person's account cannot list
    When add_place is called with it
    Then it fails with FILE_FOLDER_UNREADABLE

  Scenario: Edge case — the same folder added twice is one place
    Given "Supplier quotes" is already a place
    When add_place is called with the same canonical path through a symbolic link
    Then it fails with FILE_PLACE_EXISTS naming the existing place id

  Scenario: Happy path — a run's write keeps the earlier content as version 1
    Given "Q3/summary.md" exists with no version history
    When write_version is called with origin run "0192a1c2-3344-7556-8677-8899aabbccdd" and tool "write_file"
    Then versions("Q3/summary.md") returns version 1 with origin person and version 2 with origin run
    And the file on disk holds the new bytes
    And a PlaceChange Modified with by_ordin true is broadcast

  Scenario: Error path — a write after the file changed is refused
    Given the person edited "Q3/summary.md" after the agent read hash "aa…"
    When write_version is called with expected_hash "aa…"
    Then it fails with FILE_CHANGED_MEANWHILE and the file is unchanged

  Scenario: Error path — a path that escapes the place is refused
    When read_file is called with path "../secrets.txt"
    Then it fails with FILE_PATH_ESCAPES_PLACE

  Scenario: Edge case — a change made while ordin was closed is found at start
    Given "Q3/rates.md" was edited in another app while ordin was not running
    When the File Service starts and rescans the watched place
    Then a PlaceChange Modified with by_ordin false is broadcast for "Q3/rates.md"
    And, because the file has version history, a new version with origin person is recorded

  Scenario: Happy path — search finds a name and a text match within one second
    Given 20 workspaces whose places hold 100,000 indexed files in all
    When search is called for "Kestrel day rate" over every place
    Then the first results are returned within 1 second
    And name matches come before text matches, each text match with a snippet of at most 160 characters

  Scenario: Edge case — search while the index is still being built reports coverage
    Given a place whose index holds 41,200 of 58,000 files
    When search is called over that place
    Then coverage is indexed 41200 and total 58000

  Scenario: Error path — the system bin is unavailable
    Given the platform reports no bin for the volume
    When move_to_bin is called
    Then it fails with FILE_BIN_UNAVAILABLE and the file still exists

  Scenario: Happy path — grants reach the Agent Folder Manager and the Rules Engine
    When publish_grants is called for workspace W with one read-and-change grant on place P
    Then the Agent Folder Manager receives one WorkspaceGrant and the Rules Engine one GrantedPlace, each with P's path

  Scenario: Error path — a published copy cannot skip a state
    Given a published copy in state ready_to_publish
    When set_published_copy_state is called with current
    Then it fails with FILE_COPY_TRANSITION_INVALID

  Scenario: Edge case — a person's saved edit to a working-copy document is held
    Given "Supplier summary.md" in a working_copy place
    When save_person_edit is called
    Then held_edits lists it until mark_edit_sent is called

  Scenario: Error path — the agent cannot remove a duty's STOP file
    Given a WorkFolder with protected path "/.agent-run/watch-readiness/STOP" and that file stored
    When the agent calls delete on "/.agent-run/watch-readiness"
    Then the refusal text holds "cannot be removed by the agent" and the file is still stored
    And operator_remove of the same path succeeds

  Scenario: Error path — a bundle path is read-only for the agent
    When the agent calls write on "/AGENTS.md"
    Then the refusal is "Error: /AGENTS.md is read-only (bundle path)"

  Scenario: Edge case — an empty writable-paths list makes the work folder read-only for the agent
    Given a WorkFolder with writable_paths Some([])
    When the agent calls write on "/plans/a.md"
    Then the refusal is "Error: /plans/a.md is outside the writable paths of this agent"

  Scenario: Happy path — an email attachment is saved after the safety check
    Given workspace W's own folder is place P and holds "quote.pdf"
    When save_incoming is called with P, "quote.pdf" and a PDF of 180 KB
    Then the file is written as "quote (2).pdf" and SavedFile.hidden_content_found is false
    And the journal holds file_received for P

  Scenario: Error path — a program received by email is refused
    When save_incoming is called with file name "invoice.pdf" and bytes starting with "MZ"
    Then it fails with FILE_INCOMING_REFUSED and no file is written

  Scenario: Edge case — hidden text is reported but the file is kept
    Given a Markdown file whose text holds U+200B
    When save_incoming is called with it
    Then the file is written and hidden_content_found is true

  Scenario: Error path — an agent without a grant cannot read a place
    Given workspace W's published grants give agent A a grant on place P only
    When read_for_agent is called for agent A, workspace W and place Q
    Then it fails with FILE_NOT_GRANTED

  Scenario: Happy path — a binned file is put back from its ticket
    Given "notes/plan.md" in place P has no version history
    When move_to_bin is called and then restore_from_bin with the returned ticket
    Then "notes/plan.md" holds its earlier bytes and versions lists a version with origin person

  Scenario: Error path — restore does not overwrite a new file
    Given a ticket for "notes/plan.md" and a new file now at that path
    When restore_from_bin is called
    Then it fails with FILE_RESTORE_TARGET_EXISTS and the new file is unchanged

  Scenario: Happy path — a run's write tells subscribers its version
    When write_version is called for "Q3/summary.md" with origin run R
    Then the PlaceChange broadcast carries version 2 and origin run R

  Scenario: Happy path — the operator checks a work-folder file exists
    Given a WorkFolder holding "/plans/a.md"
    When operator_exists is called with "/plans/a.md" and then with "/plans/b.md"
    Then it returns true and then false
    And operator_exists on "/AGENTS.md" fails with WF_BUNDLE_PATH
```

## Performance / Security / Observability

- **Performance targets.** `list_folder` first page ≤ 300 ms p95 at 100,000 files in a place (A-21); `search` first results ≤ 1 s p95 across all of a person's workspaces at A-21's limits (A-21, C-36); `place`, `versions`, `published_copies_of` ≤ 50 ms p95 (*chosen here*, part of A-03's 150 ms); a watcher event reaches subscribers ≤ 1 s after the debounce window; start-up rescan of 100,000 unchanged files ≤ 60 s in the background, never blocking start (A-03's 3 s); resident memory for indexing ≤ 200 MiB (*chosen here*). Index text extraction runs on at most 2 blocking threads.
- **Security.** Paths come only from the system folder picker or a drop (02:722); every relative path is checked to stay under its place after resolving links; protected locations are refused through the Rules Engine; agent folders and worktrees are never listed; previews never interpret markup (SVG as image only, Markdown as text); the version store is mode `0700`; files in places are never deleted, only moved to the system bin; the work folder enforces the bundle, writable-path and protected-path rules before any storage call. Service API inputs are typed with unknown fields refused (SA-API-02).
- **Never logged.** File content, extracted text, search queries, snippets, absolute paths of the person's folders (logs carry `place_id` and the extension only), work-folder content.
- **Observability (desktop and personal server: logs only, SA-XC-04/05).** `tracing` events with `component = "files"`: `place_added {place_id, kind}`, `place_removed {place_id}`, `place_missing {place_id}`, `index_build_started {place_id}`, `index_build_finished {place_id, indexed, total, skipped, elapsed_ms}`, `index_extract_failed {place_id, kind, error_class}`, `watch_failed {place_id, error_class}`, `file_version_written {place_id, version, origin_kind, run_id?}`, `grants_published {workspace_id, count}`, `versions_pruned {removed, bytes_freed}`, `work_folder_unreachable {operation, error_class}`. **Agent profile:** no metric of its own (Metrics.md N-1: only the 50 families of the closed list exist (49 before ADR-107); work-folder changes are counted by the Caller API's `ordin_work_folder_changes_total{action}`); refusals are logged with their `code`; `work_folder.<operation>` with no path or content is a local `tracing` span only, never exported (Tracing.md T-9: the exported spans are the five of the Telemetry allow list).

## Gaps

None.

---

## Amendment January 2026 — Moving a file (ADR-104)

> Source: decision 84 (the user's decisions K1–K9 of January 2026); HLD revision 0.52.0, ADR-104 (a knowledge page's file follows its title, keeping every earlier version). Every rule below adds to the sections above; nothing above changes.

### Purpose (addition)

`move_file` renames or moves one file inside a place and keeps its version history under the new path, so a renamed knowledge page keeps **Use this version** for every earlier version (G11). It is the only way this service moves a file; a move made by another app is still seen by the watcher as `Renamed { from }`, whose version rows this amendment also carries to the new path.

### Public Interface (additions)

```rust
impl FileService {
    /// Moves `from` to `to` inside `place_id` (places of kind `workspace_folder` only); the version rows,
    /// the index row and any held edit follow the file. Returns the latest version, now at `to`.
    pub async fn move_file(&self, place_id: PlaceId, from: &str, to: &str) -> Result<FileVersion, FileError>;
}
// FileError gains:
    #[error("FILE_MOVE_TARGET_EXISTS")] MoveTargetExists,
```

| Item | Called by |
|---|---|
| `move_file` | Knowledge Service (a page renamed in ordin, KnowledgeService.md amendment January 2026 — Page links, §Q) |
| `versions`, `list_folder` (additional caller) | Knowledge Service (`Removed` of a page file; the start-up scan of `knowledge/`) |

No Service API command is added: the person renames a page through `knowledge.save_edit`.

### Internal Logic (additions)

**15. `move_file(place_id, from, to)`.**

1. Normalise both paths (step 4.1); either escaping the place → `FILE_PATH_ESCAPES_PLACE`. The place must exist (`FILE_PLACE_NOT_FOUND`) and be of kind `workspace_folder` (else `FILE_PROTECTED_LOCATION`). `from` missing → `FILE_NOT_FOUND`. `from` equal to `to` → return the latest version, nothing done.
2. A file at `to` that is not `from` itself (paths compared case-insensitively on macOS and Windows, exactly on Linux) → `FILE_MOVE_TARGET_EXISTS`, nothing moved. A move that changes only letter case is done as two renames through a temporary name in the same folder.
3. Baseline as step 6.4 when `from` has no version row, so the history starts before the move.
4. Create `to`'s missing folders; `std::fs::rename(from, to)`; failure → `FILE_WRITE_FAILED` (retryable), nothing else changed. Record both paths in the recent-writes map, so the watcher's rename pair is broadcast once as `PlaceChange { change: Renamed { from }, by_ordin: true, version: <latest>, … }`.
5. In one transaction: `UPDATE file_versions SET path = :to WHERE place_id = :p AND path = :from`; move the `file_index` row (`path`, `parent`, `name`) and its `file_index_fts` row; `UPDATE held_edits SET path = :to …` for the same key; `UPDATE published_copies SET original_key = 'place:<place_id>:<to>' WHERE original_key = 'place:<place_id>:<from>'` (copies of a knowledge page are keyed `page:<id>` and are not touched). A unique violation on `file_versions` (versions already recorded at `to`) → the transaction is rolled back, the file is renamed back, `FILE_MOVE_TARGET_EXISTS`.
6. Journal `file_moved` with `place_id` and the version count (no path text).

**5a. Renames seen by the watcher (addition to step 5.2).** A rename pair not made by `move_file` (another app renamed the file) also runs step 15.5 for its two paths before `Renamed { from }` is broadcast, so the history follows a rename made outside ordin; a unique violation keeps both histories where they are and is logged `file_move_history_kept {place_id}`.

### Error Table (rows added)

| Condition | Status | Code | Response Body |
|---|---|---|---|
| `move_file` onto a path where another file exists, or whose versions already exist there | `Err(permanent)` | `FILE_MOVE_TARGET_EXISTS` | — (Knowledge Service picks the next name) |
| `move_file` in a place that is not a workspace's own folder | `Err(permanent)` | `FILE_PROTECTED_LOCATION` | — (caller defect, logged) |

### Acceptance Criteria (Gherkin, added)

```gherkin
Feature: File Service — moving a file

  Scenario: Happy path — the history follows the file
    Given "knowledge/Supplier rates.md" in workspace folder place P with versions 1 to 3
    When move_file(P, "knowledge/Supplier rates.md", "knowledge/Supplier day rates.md") is called
    Then versions(P, "knowledge/Supplier day rates.md") lists versions 1 to 3
    And versions(P, "knowledge/Supplier rates.md") is empty
    And one PlaceChange Renamed from "knowledge/Supplier rates.md" with by_ordin true is broadcast

  Scenario: Edge — only the letter case changes
    When move_file(P, "knowledge/rates.md", "knowledge/Rates.md") is called on macOS
    Then the file is named "Rates.md" and keeps its versions

  Scenario: Error — the target exists
    Given "knowledge/Day rates.md" exists in P
    When move_file(P, "knowledge/Supplier rates.md", "knowledge/Day rates.md") is called
    Then it fails with FILE_MOVE_TARGET_EXISTS and both files are unchanged

  Scenario: Error — not a workspace folder
    Given place Q of kind persons_folder
    When move_file(Q, "a.md", "b.md") is called
    Then it fails with FILE_PROTECTED_LOCATION

  Scenario: Edge — another app renames a file
    Given "knowledge/a.md" in P with versions 1 to 2
    When another app renames it to "knowledge/b.md"
    Then versions(P, "knowledge/b.md") lists versions 1 to 2 and a PlaceChange Renamed with by_ordin false is broadcast
```

### Performance, Security, Observability (additions)

- **Performance:** `move_file` p95 ≤ 50 ms for a file with 100 versions, excluding the operating system's rename.
- **Security:** both paths are normalised and confined to the place (step 4.1); only a workspace's own folder is moved in; nothing is overwritten.
- **Observability:** journal `file_moved {place_id, versions}`; log `file_moved {place_id}`, `file_move_history_kept {place_id}` (warn).

### Gaps

None.

## Amendment January 2026 — A person's edit (D-4)

> **Status:** Approved by the user 2026-01-10 ("proceed with recommendations"). Counterpart: `components/ServiceApi.md`, SVC-R1-4.

- **FS-R1-1** `FileService::write_person_edit(place_id: PlaceId, path: &str, bytes: Vec<u8>) -> Result<FileVersion, FileError>` writes a new version of the file with `FileVersionOrigin::Person` and emits the `PlaceChange` with `by_ordin = false`: the person wrote it, so the Confluence Adapter and the Push Service treat the change as the person's own. Everything else is `write_version`'s: the same refusals, the same version row, the same index update. `files.save_edit` calls it with the input's `text` as UTF-8 bytes.

```gherkin
  Scenario: Happy path — a person's edit is a new version by the person (FS-R1-1)
    Given a file in a place
    When write_person_edit is called with new bytes
    Then the new version's origin is Person and the PlaceChange has by_ordin false

  Scenario: Error path — a path outside the place (FS-R1-1)
    When write_person_edit is called with a path that leaves the place
    Then the error is the one write_version gives for it
```

## Amendment January 2026 — Folder paths in their plain form on Windows

*Amended January 2026 (Approved by the user 2026-01-29). On Windows the operating system resolves a folder to the verbatim form `\\?\C:\...`, which the command interpreter refuses (it starts in `C:\Windows` instead) and which no `file:///C:/...` address lies under. The user's decision of 29 January 2026: a resolved folder path keeps its resolved meaning but is kept and handed on in the plain form `C:\...` whenever that form names the same folder.*

- **FS-PATH-1** Every canonicalisation this service makes — `add_place` (Internal Logic 2.1), `locate` (2.9), `open_agent_write` and the confinement of a relative path under a place root — passes the operating system's result through `ordin_types::paths::plain_form` (SharedTypes.md ST-PATH-1). So the `places.path` stored, the `Place.path` returned, the duplicate check of 2.4 and every prefix comparison with a place root all use the plain form `C:\...` on Windows whenever it names the same folder. Symbolic links stay resolved, and `..` is refused or resolved exactly as before. On macOS and Linux nothing changes.
- **FS-PATH-2** (*assumed here*) A `places` row written before FS-PATH-1 is not rewritten: no Windows installation holds one, since the desktop program has not been delivered for Windows before this rule.

```gherkin
  Scenario: Happy path — a place root is stored in the plain form (FS-PATH-1)
    Given a folder C:\Users\me\project on Windows
    When add_place is called with it
    Then the place's path is C:\Users\me\project, without the \\?\ prefix

  Scenario: Edge case — a path inside the place is located (FS-PATH-1)
    Given a place whose folder is C:\Users\me\project
    When locate is called with C:\Users\me\project\src\main.rs
    Then the place and the relative path "src/main.rs" are returned
```

## Amendment January 2026 — A fetched file's first version

> **Status:** amended January 2026 (user decision 2026-01-30, "proceed with recommendations"). Source: Phase 5 of the UI walk on Windows — every approved **Send back** of a Confluence page failed with `PUSH_STORE_FAILED`. WorkspaceService.md gives a fetched item `local_version: 1` and adds 1 on each change, and PushService.md reads the approved bytes by that number as a File Service version number; step 10 of `store_fetched` recorded no version for a path with no history, so an agent's first edit was File Service version 1 while the item counted 2, and the version the card named could not be read.

- **FS-FETCH-1 The first fetch is version 1** *(replaces "when the path already has version history" in step 10)*. `store_fetched` stores the fetched bytes as a new version, origin `Person`, whenever their hash differs from the path's latest version — including when the path has no version yet, which makes the fetched bytes version 1. A fetch of bytes equal to the latest version records none. The File Service's version numbers of a working-copy item and the item's `local_version` then count the same changes; the origin's bytes as first read are kept as a version, so *Keep Ordin's* and a restore can reach them.

```gherkin
  Scenario: Happy path — a fetched file is version 1 and an agent's edit version 2 (FS-FETCH-1)
    Given a working-copy place with no history for "Rates.confluence.xhtml"
    When the Workspace Service stores the fetched page
    Then the file has version 1 with origin Person
    When an agent writes the file
    Then the file has version 2
```

### Gaps

None.


## Amendment January 2026 — A Word, Excel or PowerPoint file's text as its preview

> **Status:** amended January 2026 (user decision 2026-01-30, "proceed with recommendations"). Source: the journeys on Windows — a Word file's document page showed only **Open in its app** and **Ask Ordin about this**, because Internal Logic 4.5 gives office kinds `None` on Windows and Linux, and the screens draw nothing for `None`.

- **FS-PV-1 Office text when there is no thumbnail** *(amended January 2026)*. Internal Logic 4.5's office branch is unchanged on macOS while `qlmanage` gives a thumbnail. Otherwise a `docx`, `xlsx` or `pptx` file of at most `INDEX_MAX_SOURCE_BYTES` gives `Text { markdown: false }`: the text the index reads from it (Internal Logic 5.4: `word/document.xml`, `xl/sharedStrings.xml`, `ppt/slides/slide*.xml`), each paragraph (`w:p`, `a:p`) on its own line, trailing white space removed, cut to `PREVIEW_TEXT_BYTES` with `truncated` set when longer. A file whose text cannot be read, one with no text, and the other office kinds (`doc`, `xls`, `ppt`, `odt`, `ods`, `odp`, `rtf`) give `None`, as before. The index's text gains the same line ends; nothing else in it changes.

```gherkin
  Scenario: Happy path — a Word file's preview is its text (FS-PV-1)
    Given a Word file whose body holds the paragraphs "Supplier terms" and "Payment within 30 days."
    And no thumbnail is made on this computer
    When the person opens it
    Then preview answers the text "Supplier terms" and "Payment within 30 days." on two lines, not Markdown
```

### Gaps

None.


## Amendment February 2026 — Agents read a document's text (SA-FS-DOC-1 to SA-FS-DOC-5)

> **Status:** Approved by the user, February 2026 ("Ordin should give agents a tool that reads the text of documents and that can also read compressed pdf generated by confluence downloads via web browsers"). Source: the 0.2.1-test.10 smoke test — a Document agent on the Copilot CLI found an attached PDF (a Confluence page saved from a browser) but could not read it: the CLI reads plain text only, and no agent tool returned a document's text. The Claude Code harness reads PDFs itself; this gives every harness the same through ordin. Every section above stays in force.

- **SA-FS-DOC-1 The `documents` server.** The File Service serves one MCP server, `documents`, through the MCP Front. *Amended 2026-02-12 (user decision, "go with option A"): the File Service keeps no edge to the MCP Front (2B-2 D4, ArchitectureTest.md). It offers the reading as `FileService::document_reader() -> Arc<DocumentReader>` (`DocumentReader::check(&Value)`, `read(&DocumentCall, &Value)`, `session_closed(RunId)`; `DocumentCall` carries `run_id`, `workspace_id`, `agent_instance_id`, `deadline` and `cancel`), and the program wraps it as the provider (`apps/desktop/src/document_tools.rs`, `document_tool_provider(&FileService)`), as the Agent Loader wraps `WorkFolder` on the agent shape.* The provider: provider id `file-service-documents`, one tool, `read_document`, offered to every session (`offer` returns it whatever the `SessionGrant`) and `sandbox_callable`. Description: "Read the text of a PDF, Word, PowerPoint, Excel, Markdown or text file, in parts." Arguments: `path` (absolute, 1–4096 bytes, no NUL; required) and `from` (whole number ≥ 0, the character to start at; default 0); any other field is refused. `check_arguments` refuses a missing, relative or over-long `path` at `/path`, a negative or non-whole `from` at `/from`, an unknown field at `/<name>`.
- **SA-FS-DOC-2 What is read.** The kinds of `is_text_kind`, Markdown (kept as its source, not stripped), `docx`, `xlsx`, `pptx` (as Internal Logic 5.4) and `pdf`. A PDF is read with `lopdf`, every page in order: Flate-compressed content streams, object streams and cross-reference streams (PDF 1.5) included, and the fonts' `ToUnicode` maps, so a page printed to PDF by a browser (Chrome, Edge) gives its text. A simple font (any `Subtype` but `Type0`) that has a `ToUnicode` map is read through that map, not its `Encoding` *(amended February 2026; the user's Confluence page saved from Chrome on a Mac came out scrambled: Chrome writes a system font as a font whose `Encoding` names its glyphs `/g1`, `/g2`, and `lopdf` prefers `Encoding` to `ToUnicode`)*. The Latin ligatures U+FB00–U+FB06 become their letters (`ﬁ` → `fi`). The text kept is at most `DOC_MAX_TEXT_BYTES` (8 MiB), cut at a character boundary. Test evidence: `crates/ordin-files/tests/fixtures/browser-printed.pdf`, printed by Chrome from `browser-printed.html` beside it, and the same file re-saved with object streams.
- **SA-FS-DOC-3 The call.** In order:
  1. The path with symbolic links resolved (`canonicalize`); none → `FILE_NOT_FOUND`.
  2. `RulesEngine::check_path_access { workspace_id: ctx.workspace_id, agent: ctx.agent_instance_id, crew_charter_id: None, path: <resolved>, access: Read }` (Rules K.5: the agent's own folder or a folder granted to it in the workspace). Not `Allow` → `FILE_NOT_GRANTED` ("This file is outside the folders you may read. Ask the person to allow its folder."). The check is on the resolved path, so a link inside an allowed folder to a file outside it is refused.
  3. Not a regular file → `FILE_NOT_FOUND`; a kind outside SA-FS-DOC-2 → `FILE_DOC_KIND_UNSUPPORTED`; larger than `INDEX_MAX_SOURCE_BYTES` (50 MB) → `FILE_TOO_LARGE`.
  4. The session's held text, when it is of the same resolved path with the same modification time; otherwise:
  5. The extraction on a blocking thread, one of the File Service's two extraction slots, within 30 s or the call's deadline, whichever is sooner, and stopped by the call's cancellation. A failed read or parse, or the time running out → `FILE_DOC_UNREADABLE` (not retryable; cancelled → retryable).
  6. Text that is empty or only white space → `FILE_DOC_NO_TEXT` ("…it may be scanned pages. Ask the person for a text copy.").
  The file is never changed and no version is written. The session holds the last document it read, dropped at `session_closed`.
- **SA-FS-DOC-4 Parts.** A call answers the characters `from` to `from + DOC_PART_CHARS` (10,000, below the MCP Front's 12,000-character trim so a part is not cut again). When more follows, the text ends with a blank line and `[More text follows: call read_document again with from: <next>. The document has <n> characters.]`. `from` at or past the end answers `[No more text: the document has <n> characters.]`. `structured` is `{ characters, from, next }`, `next` null at the end.
- **SA-FS-DOC-5 Logging.** `document_read { run_id, elapsed_ms }` (info) after an extraction; `document_refused { run_id, class }` (warn) for `FILE_NOT_GRANTED`, `timed_out`, `no_text`, `io` or an extraction class (`pdf`, `archive`, `xml`). No path, file name or text is logged (SA-OBS-01).

Error codes added to `ALL_CODES`: `FILE_DOC_KIND_UNSUPPORTED`, `FILE_DOC_NO_TEXT`, `FILE_DOC_UNREADABLE`; `FILE_NOT_FOUND`, `FILE_NOT_GRANTED` and `FILE_TOO_LARGE` are reused.

```gherkin
Feature: Agents read a document's text (SA-FS-DOC-1 to SA-FS-DOC-5)

  Scenario: Happy path — a browser-printed PDF in an allowed folder
    Given a PDF printed by Chrome in a place granted to the agent for reading
    When the agent calls read_document with its absolute path
    Then the answer holds the page's text, its table cells and accented words, with "fi" for the ligature

  Scenario: Edge case — compressed object streams
    Given the same PDF saved as PDF 1.5 with object streams and a cross-reference stream
    When the agent reads it
    Then the answer holds the same text

  Scenario: Error — a folder the person did not allow
    Given a PDF in a place not granted to the agent
    When the agent reads it
    Then the call fails with FILE_NOT_GRANTED and nothing is read

  Scenario: Edge case — a long document
    Given a text of 20,007 characters
    When the agent reads from 0, then from 10,000, then from 20,000
    Then the parts are 10,000, 10,000 and 7 characters, and the first two say where to read on
```

### Gaps

None.

## Amendment 2026-02-11 — A document named by its folder and path (SA-FS-DOC-6)

> **Status:** user decision 2026-02-11. Source: 0.2.1-test.14 smoke test — Ordin had no full path for an attached PDF. Ordin's Attached line names a file by its folder and the path inside it (OrdinHost.md OH-ATT-1, OH-KP-1: `place:<place id>:<path>`), never its full path, and SA-FS-DOC-1 refused anything but a full path, so Ordin could not read an attached file itself (the 27 November log: `read_document` → `MCP_ARGUMENTS_INVALID` twice). Amends SA-FS-DOC-1 and SA-FS-DOC-3 step 1.

- **SA-FS-DOC-6 A place reference.** `read_document`'s `path` is either an absolute path, as before, or `place:<place id>:<path>`: a `PlaceId` and a path relative to that place's folder, with no `..`, root or prefix component and not empty. A reference that is malformed is `MCP_ARGUMENTS_INVALID` at `/path`, before the call. At the call, the place's folder (`FileService::place`) joined with the path is the file; an unknown place id is `FILE_NOT_FOUND`. From there SA-FS-DOC-3 runs unchanged from step 1: the link-resolved file must lie in the agent's own folder or a folder it holds read access to, so a reference grants nothing a full path would not. The tool's description and argument form name both forms.

| Condition | Outcome |
|---|---|
| `place:<id>:<path>` of a file in an allowed folder | the document's text, as for a full path |
| `place:<id>:<path>` in a folder the agent may not read | `FILE_NOT_GRANTED` |
| an unknown place id | `FILE_NOT_FOUND` |
| a path with `..`, a root, or none; an id that is not an id | `MCP_ARGUMENTS_INVALID` at `/path` |

```gherkin
Feature: A document named by its folder and path (SA-FS-DOC-6)

  Scenario: Happy path — a place reference from the Attached line is read
    Given a PDF at specs/Agent-Platform.pdf in a folder the agent may read
    When the agent calls read_document with path "place:<that folder's id>:specs/Agent-Platform.pdf"
    Then the document's text is returned

  Scenario: Error path — a place reference to a folder not allowed
    Given a PDF in a folder the agent may not read
    When the agent calls read_document with that folder's place reference
    Then the answer is FILE_NOT_GRANTED
```

### Gaps

None.


## Amendment 2026-02-11 — A Confluence page's words (SA-FS-DOC-7)

> **Status:** user decision 2026-02-11 (plan 09 Phase 2). Source: a linked Confluence page is stored as `<title>.confluence.xhtml` (WorkspaceService.md WS-RD-1), a kind `read_document` refused with `FILE_DOC_KIND_UNSUPPORTED`. Amends SA-FS-DOC-2.

- **SA-FS-DOC-7 XHTML.** `xhtml` is a text kind. `read_document` answers its words, not its markup: tags are dropped; the end of `p`, `div`, `li`, `tr`, `h1`–`h6`, `pre`, `blockquote` and every `br` starts a new line; the end of a `td` or `th` adds ` | `; `&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&nbsp;` and numeric references become their characters (any other entity stays as written); each line is trimmed and runs of blank lines become one. Macros (`ac:` elements) lose their tags and keep the text inside them.

```gherkin
Feature: A Confluence page's words (SA-FS-DOC-7)

  Scenario: Happy path — a page with a heading, a table and a macro
    Given a file "Rates.confluence.xhtml" holding a heading, a two-column table and an info macro
    When an agent reads it with read_document
    Then the answer holds the heading, each table row as "cell | cell |" and the macro's text, and no "<"
```

### Gaps

None.

## Amendment 2026-02-14 — HTML and XHTML files as cleaned pages (FS-HP-1 to FS-HP-5)

> **Status:** Approved by the user 2026-02-14 ("approve phase 14b as written"; plan 10 Phase 14b; user request 2026-02-12; cleaner `ammonia` 4.2.5 approved by the user 2026-02-14 after plan 10 Phase 14a). Amends Internal Logic 4.5 and the `Preview` type; narrows the Security line "previews never interpret markup" for these kinds only: the markup is cleaned here and drawn by the screens in a sandboxed frame (ScreensModule.md SM-HP-1).

```rust
pub enum Preview {
    // … Image, Pdf, Text, Thumbnail, None unchanged …
    /// A cleaned HTML page for `html`, `htm`, `xhtml` (FS-HP-1); `source` is the file's text as `Text` gives it.
    Page { html: String, source: String, truncated: bool },
}
```

- **FS-HP-1 Which files.** A file whose kind is `html`, `htm` or `xhtml` and whose size is at most `PREVIEW_TEXT_BYTES` gives `Page`. `htm` becomes a text kind as well. A larger file gives `Text { markdown: false, truncated: true }` as before. `source` holds the file's text decoded as UTF-8 with replacement; `truncated` is `false`.
- **FS-HP-2 Cleaning.** `html` is the file cleaned by `ammonia` 4.2.5 with its default tag and attribute lists, and also: `a` removed with its text kept (a link is drawn as its words); URL schemes limited to `data`; no `style` attribute and no `style` element; `rel` not added. So no `script`, `on*` attribute, `iframe`, `object`, `embed`, `form`, `input`, `svg`, `math`, `meta`, `link` or `base` survives, and no `http:`, `https:`, `javascript:` or `vbscript:` URL survives.
- **FS-HP-3 Images from the page's folder.** An `img` whose `src` is a relative path that, resolved against the file's folder, stays inside the same place (FS-PATH-1), names an existing `png`, `jpg`, `jpeg`, `gif` or `webp` file of at most 20 MiB, gets `src="data:<media type>;base64,…"`. Every other `img` `src` (absolute, outside the place, missing, another kind, larger) is removed; the `img` keeps its `alt`. At most 32 images or 20 MiB in all are inlined; any after that lose their `src`.
- **FS-HP-4 Confluence storage format.** A file whose name ends `.confluence.xhtml` (any case) is first mapped, then cleaned as FS-HP-2: `ac:structured-macro` `code` → `<pre><code>` of its `ac:plain-text-body`, with the `language` parameter as a `p` above it when present; `info`, `note`, `warning`, `tip` → `<blockquote>` of its `ac:rich-text-body`; `ac:image` with `ri:attachment ri:filename="f"` → `<img src="f" alt="f">` (then FS-HP-3); `ac:image` with `ri:url` → nothing; `ac:task-list` → `<ul>` with each `ac:task` as `<li>` starting "☐ " or, when `ac:task-status` is `complete`, "☑ "; any other `ac:structured-macro` → `<p>Confluence macro: <name></p>`; any other `ac:` or `ri:` element → its text. The mapping uses the existing storage-format reader (`crates/ordin-confluence` is not a dependency: the reader lives in `crates/ordin-files`, `quick-xml`).
- **FS-HP-5 Failure.** A file that cannot be decoded or cleaned gives `Text { markdown: false }` as before; `preview` raises no new error.

```gherkin
Feature: HTML and XHTML files as cleaned pages (FS-HP)

  Scenario: Happy path — a saved web page (FS-HP-1, FS-HP-2, FS-HP-3)
    Given "notes/page.html" with a heading, a table, a link, a script, an onclick attribute and an <img src="pic.png">, and "notes/pic.png"
    When preview is asked for "notes/page.html"
    Then the answer is a Page whose html has the heading, the table and the link's words, no "<script", no "onclick", no "href", and the picture as a data URL
    And whose source is the file's text

  Scenario: Error case — remote and outside images are dropped (FS-HP-3)
    Given a page with <img src="https://example.com/t.png"> and <img src="../../outside.png">
    When preview is asked for it
    Then neither img has a src

  Scenario: Happy path — a Confluence page (FS-HP-4)
    Given "Rates.confluence.xhtml" with a code macro, an info panel, a table and a jira macro
    When preview is asked for it
    Then the html has a pre block, a blockquote, the table and the line "Confluence macro: jira"

  Scenario: Edge case — a large file stays text (FS-HP-1)
    Given a 300 KiB "big.html"
    When preview is asked for it
    Then the answer is Text with truncated true

  Scenario: Security — a hostile page (FS-HP-2)
    Given a page holding script, on* attributes, iframe, object, embed, form, svg and math with script, javascript: and vbscript: links, meta refresh and a noscript mutation
    When preview is asked for it
    Then the html contains no "<script", no " on" attribute, no "javascript:", no "http"
```

### Gaps

None.

## Amendment 2026-02-17 — The files a run wrote (FS-RUN-1) (plan 13 Phase 2; user decision 2026-02-17)

> **Status:** Approved by the user 2026-02-17 ("approve phase 2 spec as written, build it"). Counterpart: OrdinHost.md OH-RF-1 to OH-RF-4 (the only caller). Evidence read: Internal Logic 6a and `crates/ordin-files/src/attribution.rs` (a run's writes are kept as versions with origin `Run { run_id, tool }`); `crates/ordin-files/src/versions.rs` (`origin` is stored as the JSON of `FileVersionOrigin`, tagged `kind`, so a run's version holds `"kind":"run"` and `"run_id"`); `crates/ordin-files/src/sql/sqlite_v1.sql` (`file_versions`, index `file_versions_created` on `created_at`). No table, column or index is added.

```rust
/// One file a run wrote: its newest version by that run.
pub struct WrittenFile {
    pub place_id: PlaceId,
    pub path: String,
    pub file_version_id: FileVersionId,
    pub created_at: Timestamp,
}
```

- **FS-RUN-1 `files_written_by_run(run_id, since, limit)`.** Reads `file_versions` rows with `created_at >= since` (so the existing `file_versions_created` index bounds the scan) whose `origin` has `kind` `run` and `run_id` equal to `run_id` (`json_extract(origin, '$.kind') = 'run' AND json_extract(origin, '$.run_id') = ?`, a bound parameter). Rows are grouped by `(place_id, path)`, keeping the newest by `created_at`, and returned newest first, at most `limit` (1 to 200; outside → `FileError::Invalid("FILE_LIMIT_INVALID")`). A place that has since been removed still returns its rows: the caller decides how to show them. Read only; nothing is journalled. Datastore errors → `FileError::DatastoreUnavailable`.

```gherkin
Feature: The files a run wrote (FS-RUN)

  Scenario: Happy path — each file once, newest first (FS-RUN-1)
    Given run R kept versions 1 and 2 of "a.md" and version 1 of "b.md" after time T
    And run S kept a version of "c.md"
    When files_written_by_run(R, T, 50) is read
    Then it answers "b.md" and "a.md" version 2, newest first, and not "c.md"

  Scenario: Edge case — versions before since are not read (FS-RUN-1)
    Given run R kept a version of "a.md" before T
    When files_written_by_run(R, T, 50) is read
    Then it answers nothing

  Scenario: Error path — a limit outside 1 to 200 (FS-RUN-1)
    When files_written_by_run(R, T, 0) is read
    Then it fails with FILE_LIMIT_INVALID
```

### Error table additions

| Condition | Behaviour | Code | Message |
|---|---|---|---|
| `limit` outside 1 to 200 | Refused, nothing read | `FILE_LIMIT_INVALID` (new) | "The limit must be from 1 to 200." |

### Gaps

None.

## Amendment 2026-02-18 — The person moves a file or folder within the workspace (FS-MV-1 to FS-MV-7) (plan 13 Phase 9; Approved)

> **Status:** Approved by the user 2026-02-18 ("approve phase 9 spec as written"). Counterparts: OrdinDesktop.md DSK-SIF-1 to DSK-SIF-3 (show in folder), ScreensModule.md SM-MV-1 to SM-MV-8 (menu items, drag, the name-clash question).
>
> Evidence read: the Amendment January 2026 — Moving a file (ADR-104), Internal Logic 15 and 5a, built as `crates/ordin-files/src/moving.rs` (`move_file`, `carry_history`, workspace-folder places only, one file, one place); Internal Logic 7 (`move_to_bin`, `BinTicket`); *Agent write claims* (`agent_write_open`, `claim_over` in `crates/ordin-files/src/attribution.rs`, where a claim with no place and no path covers every path); `crates/ordin-files/src/versions.rs` `copy_path` (version copies are kept by hash, not by place, so no copy is moved); `crates/ordin-workspaces/src/links.rs` `places(id)` and `crates/ordin-workspaces/src/service.rs` `get(id)` (`Workspace.moved_to_bin_at`); `apps/desktop/src/service_api_rows.rs` (the files commands; no move).
>
> Every section above stays in force. `move_file` keeps its one caller (the Knowledge Service) and its rules.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnClash { Ask, KeepBoth }

pub struct MoveEntry {
    pub from_place: PlaceId,
    /// Relative to `from_place`; a folder ends with `/` (as `FileEntry.path`).
    pub from: String,
    pub to_place: PlaceId,
    /// The folder it goes into, relative to `to_place`; "" is the place's root.
    pub to_folder: String,
    pub on_clash: OnClash,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Moved {
    pub place_id: PlaceId,
    /// The new path, relative to `place_id`.
    pub path: String,
}

impl FileService {
    /// Moves one file or one folder, with everything in it, to another folder of the same place or of
    /// another place. Called by: Service API `files.move`.
    pub async fn move_entry(&self, m: MoveEntry) -> Result<Moved, FileError>;
}
// FileError gains:
    #[error("FILE_MOVE_NAME_TAKEN")] MoveNameTaken { name: String },
    #[error("FILE_MOVE_IN_USE")] MoveInUse { by_run: RunId },
    #[error("FILE_MOVE_INTO_ITSELF")] MoveIntoItself,
    #[error("FILE_MOVE_PLACE_REFUSED")] MovePlaceRefused,
```

- **FS-MV-1 Which places.** Both places must exist (`FILE_PLACE_NOT_FOUND`) and be of kind `persons_folder` or `workspace_folder`. Any other kind — `working_copy` (a linked Confluence page, SharePoint location or Jira issue), `coding_task_worktree`, `agent_folder` — is refused as `FILE_MOVE_PLACE_REFUSED`, whether it is the source or the target. A place whose root holds a `.git` entry (a linked code repository's folder) is refused in the same way, as source and as target, including a move inside it: a move there is a change to the repository and belongs to git. Nothing is moved.
- **FS-MV-2 Paths.** Both paths are normalised and confined to their place (step 4.1; `FILE_PATH_ESCAPES_PLACE`). `from` missing → `FILE_NOT_FOUND`. `from` may not be a place's root. A folder moved into itself or into a folder under it → `FILE_MOVE_INTO_ITSELF`. A move to the folder it is already in, in the same place, returns the entry unchanged and does nothing.
- **FS-MV-3 In use.** When `agent_write_open` is true for `from`, or for any file under a folder `from`, or for the target path, the move is refused as `FILE_MOVE_IN_USE` with the claim's run, so the caller can name the agent. A claim that covers every path (an agent that may write anywhere) refuses every move while it is open.
- **FS-MV-4 A name already there.** The target is `to_folder` joined with `from`'s name. When something is there (compared as in step 15.2):
  - `Ask` → `FILE_MOVE_NAME_TAKEN { name }`, nothing moved.
  - `KeepBoth` → the moved entry takes the first free name of "<stem> (2)<.ext>", "<stem> (3)<.ext>", and so on.
  - Nothing is ever replaced and folders are never merged. (**Replace** was dropped on 2026-02-18, user: "as recommended": the replaced file's versions stay at the target path, so carrying the moved file's history there always clashes (FS-MV-6), and restoring the replaced file finds the moved one in its place. Plan 13 FU-008 holds the redesign.)
- **FS-MV-5 The move.** Missing folders of `to_folder` are created. The entry is moved with `std::fs::rename`. When the operating system refuses because the two places are on different disks, a file is copied, checked by hash, then the original is removed; a folder is copied file by file the same way, and the original folder is removed only when every copy is checked. A copy that fails removes what it wrote and answers `FILE_WRITE_FAILED` (retryable) with the original untouched. Every moved path is recorded in the recent-writes map, so the watcher reports each one once with `by_ordin: true`.
- **FS-MV-6 History follows.** For each moved file, step 15.5 runs with both places: `file_versions`, `held_edits`, `file_index`, `file_index_fts` and the published copies' `original_key` change their `place_id` and `path` in one transaction per move. Version copies are kept by hash and are not touched. A unique violation (versions already recorded at a target path) rolls the transaction back, moves the entry back, and answers `FILE_MOVE_NAME_TAKEN`. A file with no version row first gets its baseline (step 6.4), so its history starts before the move. Grants are per place: a file moved into another place falls under that place's grants, and none is carried with it.
- **FS-MV-7 Records.** Journal `file_moved_by_person {from_place, to_place, files, versions}` (counts only, no path text). Log `info` `file_moved {from_place, to_place, files}`; a refusal logs `info` `file_move_refused {code}`.

```gherkin
Feature: The person moves a file or folder (FS-MV)

  Scenario: Happy path — a file moves to another folder and keeps its versions (FS-MV-5, FS-MV-6)
    Given "notes/a.md" in workspace folder place P with versions 1 to 3
    When move_entry(P, "notes/a.md", P, "designs/", Ask) is called
    Then "designs/a.md" exists with versions 1 to 3 and "notes/a.md" does not

  Scenario: Happy path — between two places (FS-MV-6)
    Given "a.md" in place P with versions 1 to 2, and a persons_folder place Q
    When move_entry(P, "a.md", Q, "", Ask) is called
    Then versions(Q, "a.md") lists versions 1 to 2 and versions(P, "a.md") is empty

  Scenario: Happy path — a folder with its files (FS-MV-5)
    Given "old/x.md" and "old/sub/y.md" in P
    When move_entry(P, "old/", P, "archive/", Ask) is called
    Then "archive/old/x.md" and "archive/old/sub/y.md" exist with their versions

  Scenario: Error — a name already there, asked (FS-MV-4)
    Given "a.md" and "designs/a.md" in P
    When move_entry(P, "a.md", P, "designs/", Ask) is called
    Then it fails with FILE_MOVE_NAME_TAKEN and both files are unchanged

  Scenario: Edge — keep both (FS-MV-4)
    When the same move is called with KeepBoth
    Then "designs/a (2).md" holds the moved file


  Scenario: Error — a refused place (FS-MV-1)
    Given place W of kind working_copy
    When move_entry(P, "a.md", W, "", Ask) is called
    Then it fails with FILE_MOVE_PLACE_REFUSED and nothing moves

  Scenario: Error — a code repository's folder (FS-MV-1)
    Given a persons_folder place R whose root holds ".git"
    When move_entry(R, "src/a.go", R, "lib/", Ask) is called
    Then it fails with FILE_MOVE_PLACE_REFUSED

  Scenario: Error — an agent is writing it (FS-MV-3)
    Given run X holds an open write claim on "a.md" in P
    When move_entry(P, "a.md", P, "designs/", Ask) is called
    Then it fails with FILE_MOVE_IN_USE naming run X

  Scenario: Error — a folder into itself (FS-MV-2)
    When move_entry(P, "old/", P, "old/sub/", Ask) is called
    Then it fails with FILE_MOVE_INTO_ITSELF
```

### Service API command (added)

| Command | Input | Result |
|---|---|---|
| `files.move` | `{ "workspace_id", "from_place", "from", "to_place", "to_folder", "on_clash": "ask" \| "keep_both" }` | `Moved` |

The row first reads the workspace (`WorkspaceService::get`): one with `moved_to_bin_at` set → `FILE_MOVE_PLACE_REFUSED`. Both places must be among `WorkspaceService::places(workspace_id)`, else `FILE_PLACE_NOT_FOUND`. A person-only command: agents move files with their own tools inside their grants.

### Error table additions

| Condition | Behaviour | Code | Message (en-GB, `errors-files.ftl`) |
|---|---|---|---|
| Something with that name is in the target folder | Refused, nothing moved | `FILE_MOVE_NAME_TAKEN` (new) | "There's already something called { $name } there." |
| An agent's task is writing the file, or anything in the folder | Refused, nothing moved | `FILE_MOVE_IN_USE` (new) | "An agent is working on it. Try again when its task ends." |
| A folder into itself or a folder under it | Refused | `FILE_MOVE_INTO_ITSELF` (new) | "A folder can't go inside itself." |
| A linked page, a code repository, an agent's folder or a workspace in the Bin | Refused | `FILE_MOVE_PLACE_REFUSED` (new) | "Files can't be moved into or out of this place." |
| Copy across disks failed | Original kept | `FILE_WRITE_FAILED` (existing, retryable) | (existing) |

The sentence says "An agent", not the agent's name: no command the screens hold maps a run id to an agent's name (the plan's wording "<agent> is working on it" is narrowed here; see the plan's follow-ups).

### Gaps

None.

## Amendment 2026-02-18 — Draw.io diagrams as a diagram preview (FS-DG-1 to FS-DG-6) (plan 13 Phase 11; Approved)

> **Status:** Approved by the user 2026-02-18 ("approve 11 and 13 as drafted"). Source: plan 13 Phase 11 (user request 2026-02-17, "add rendering drawio diagrams in the central pane"); OA-8 settled by the user 2026-02-17 (option (c): draw.io's own viewer bundled into the app), with the Phase 11a spike passed on the Mac the same day; OA-9 settled by the user 2026-02-17 ("don't bundle maths"). Counterpart: ScreensModule.md SM-DG-1 to SM-DG-8 (the pane that draws it).
>
> Evidence read:
> - `crates/ordin-files/src/preview.rs:28-93` `FileService::preview` picks by `kind_of(name_of(path))`, the **last** extension only (`crates/ordin-files/src/paths.rs:52-58`). So `a.drawio.png` and `a.drawio.svg` reach the image branch (:42-55) and are drawn as images; `a.drawio.xml` reaches the text branch (`xml` in `is_text_kind`, `paths.rs:132-160`), shown as its first `PREVIEW_TEXT_BYTES` (256 KiB, `crates/ordin-files/src/lib.rs:80`); `a.drawio` matches no branch and gives `Preview::None`.
> - `crates/ordin-files/src/types.rs:71-96` `enum Preview { Image, Pdf, Text, Thumbnail, Page, None }`.
> - `crates/ordin-files/src/preview.rs:19` `IMAGE_PREVIEW_LIMIT` (20 MiB).
>
> Every section above stays in force. This amendment adds one `Preview` variant and one branch before the image and text branches; no other kind changes, and no schema changes.

- **FS-DG-1 Which files.** A file is a *diagram file* when its name, compared without regard to case, ends in `.drawio`, `.drawio.xml`, `.drawio.png` or `.drawio.svg`. `preview` checks this **before** the image, PDF, page and text branches.
- **FS-DG-2 The variant.**

  ```rust
  /// A draw.io diagram (FS-DG-2): `xml` is the file's `<mxfile>` document as saved, pages
  /// compressed or not; `pages` names each `<diagram>` in order. The screens draw it (SM-DG-1).
  Diagram {
      xml: String,
      pages: Vec<String>,
  },
  ```

  Serialised as the other variants are: `{ "kind": "diagram", "xml": "…", "pages": ["Page-1", "Page-2"] }`.
- **FS-DG-3 Finding the diagram.** The `<mxfile>` document is taken from:
  - `.drawio`, `.drawio.xml`: the whole file as UTF-8 text.
  - `.drawio.png`: the text of the PNG's `tEXt` or `zTXt` chunk whose keyword is `mxfile`, percent-decoded (draw.io writes it URI-encoded).
  - `.drawio.svg`: the value of the root `<svg>` element's `content` attribute, with its XML character references decoded.

  The document is accepted when its root element is `<mxfile>` and it holds at least one `<diagram>` child. The page names are the `name` attributes of the `<diagram>` children in document order; a `<diagram>` with no `name` is named `Page-<n>`, `n` counting from 1. A page's content is passed on as it is: a compressed page (base64 text inside `<diagram>`) is not decompressed here, because the viewer decodes it (SM-DG-3).
- **FS-DG-4 Size.** A diagram file larger than `IMAGE_PREVIEW_LIMIT` (20 MiB) is not read for a diagram and falls through to the branches it reached before this amendment (an image above the limit gives `None`, as today). A document with more than 100 `<diagram>` children gives the first 100 names only; `xml` is unchanged.
- **FS-DG-5 When it is not a diagram.** When FS-DG-3 finds no accepted `<mxfile>` (no `mxfile` chunk, no `content` attribute, text that is not XML, a root that is not `<mxfile>`, no `<diagram>`), `preview` goes on to the branches it reached before this amendment: a `.drawio.png` or `.drawio.svg` is drawn as an image; a `.drawio.xml` as text; a `.drawio` as text when it is valid UTF-8 (the first `PREVIEW_TEXT_BYTES`, `markdown: false`, `truncated` as the text branch sets it), else `None`. A failure here is never an error to the caller and is logged at `debug` as `files.diagram_not_read { reason }`, where `reason` is one of `no_mxfile`, `not_xml`, `no_pages`, `too_large`; the log carries no path and no content.
- **FS-DG-6 Older screens.** A screens build that does not know `diagram` treats an unknown kind as `None` (SM-PV-1 line). No other caller of `preview` is changed.

### Error Table (rows added)

| Condition | Error code | Behaviour |
|---|---|---|
| A diagram file with no accepted `<mxfile>` (FS-DG-5) | — | The preview it had before this amendment (image, text or `None`); `files.diagram_not_read` at debug |
| A diagram file above 20 MiB (FS-DG-4) | — | As before this amendment; `reason = too_large` |
| The file disappears between the size check and the read | `FILE_NOT_FOUND` (existing) | As every other branch of `preview` |

```gherkin
Feature: Draw.io diagrams as a diagram preview (FS-DG-1 to FS-DG-6)

  Scenario Outline: Happy path — each of the four endings gives the diagram
    Given a place holds "<file>" made by draw.io with pages "Overview" and "Detail"
    When preview is asked for "<file>"
    Then it is a Diagram with pages "Overview" and "Detail"
    And its xml has the root element mxfile

    Examples:
      | file              |
      | flow.drawio       |
      | flow.drawio.xml   |
      | flow.drawio.png   |
      | flow.drawio.svg   |

  Scenario: Edge case — a compressed page is passed on as saved
    Given "flow.drawio" whose one page is compressed
    When preview is asked for it
    Then it is a Diagram with one page
    And the page's content in xml is the compressed text as saved

  Scenario: Edge case — a page with no name
    Given "flow.drawio" whose second diagram has no name
    Then the pages are "Overview" and "Page-2"

  Scenario: Error case — a .drawio.png with no diagram inside
    Given "photo.drawio.png" is a PNG with no mxfile chunk
    When preview is asked for it
    Then it is an Image

  Scenario: Error case — an unreadable .drawio file
    Given "broken.drawio" holds text that is not XML
    When preview is asked for it
    Then it is Text with that text

  Scenario: Edge case — a plain .xml file is unchanged
    Given "settings.xml" holds an mxfile document
    When preview is asked for it
    Then it is Text
```

### Gaps

None.

## Amendment 2026-02-20 — Undo an agent's changes in a plain folder (FS-UR-1 to FS-UR-8) (plan 14 Phase 2; Approved)

> **Status:** Approved by the user 2026-02-20 ("approve phase 2 spec as written"). Counterparts: OrdinHost.md OH-UR-1 to OH-UR-3 (the undo command and what Ordin is told), ScreensModule.md SM-UR-1 to SM-UR-6 (the card's kinds, **Undo these changes…**, its confirmation and result line).
>
> **Source:** plan 14 (from plan 10 Phase 17). User decision 2026-02-20: close the shell hole with a before-run baseline of the granted folders, skipping files above 50 MiB and online-only files (macOS `SF_DATALESS`, Windows `FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`), the card saying which files could not be kept. Phase 1 spike (plan 14 Trail, 2026-02-20): a path tool's edit of a file with no history keeps no earlier content (FU-002); a shell's delete or rename of a file with history is not recorded as the run's (FU-003); a baseline costs 0.9 ms per 4 KiB file and 0.69 s per 50 MiB file.
>
> Evidence read: Internal Logic 5 (watching, step 5.5 versions only a file with history), 6 (`write_version`, step 6.4 baseline), 6a (claims; step 6a.2 "A wide claim records a change only to a file with history"; the stated limits), 7 (`move_to_bin`, `BinTicket`), 12.1 (`publish_grants` keeps `granted: HashMap<WorkspaceId, Vec<WorkspaceGrant>>`); FS-RUN-1; *Constants* (`READ_LIMIT_BYTES`, `MAX_PLACE_FILES`, `MAX_FOLDER_DEPTH`, `INDEX_MAX_SOURCE_BYTES`); `crates/ordin-files/src/service.rs` (`SQLITE_MIGRATIONS` 1 to 3, the third `sql/sqlite_v3.sql` creating `agent_write_claims`); `crates/ordin-files/src/attribution.rs` (`open_agent_write`, `settle_agent_write`, `agent_run_ended`, `agent_write_open`); `crates/ordin-hook-relay/src/writes.rs` (`AgentWrites::open(run_id, tool, target)`: no workspace and no agent instance reach the File Service); HookRelay.md SA-RECON-05 ("A claim that cannot be recorded within 1.5 s denies the call").
>
> Every section above stays in force except where a row below names what it amends.

**Why the baseline is not taken at the first wide claim.** The user's decision placed it "on a run's first wide claim". SA-RECON-05 denies a call whose claim is not recorded within 1.5 s, and the spike's numbers put a walk of 2,000 small files at 1.85 s: a baseline inside `open_agent_write` would deny the agent's first shell call in any folder of that size. `open_agent_write` also receives no workspace or agent instance, so it cannot tell which places the run was granted. FS-UR-3 therefore keeps the baseline *ahead of* every run, in the places some agent holds a grant on, and keeps it current as files appear; at a run's first wide claim it is already there. The limits (50 MiB, online-only) are the user's. *(Confirmed by the user with the approval of this amendment, 2026-02-20.)*

### Constants (added)

| Constant | Value | Source |
|---|---|---|
| `BASELINE_MAX_FILE_BYTES` | 52,428,800 bytes (50 MiB); a larger file is not kept by FS-UR-2 or FS-UR-3 | user decision 2026-02-20 |
| `RUN_CHANGES_MAX` | 5,000 change rows per run; changes beyond are not recorded | *chosen here*: a shell that installs packages or builds into a granted folder can create tens of thousands of files; rows hold no copies, so the bound is on the table and on one undo's length |
| `MACOS_SF_DATALESS` | `0x40000000` in `st_flags` | platform documentation (plan 14 Phase 1); confirmed by hand in plan 14 Phase 5 (FU-004) |
| `WINDOWS_RECALL_ON_DATA_ACCESS` | `0x00400000` in the file's attributes (`FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS`) | platform documentation (plan 14 Phase 1); confirmed by hand in plan 14 Phase 5 (FU-004) |

### Public Interface (additions)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunChangeKind { Changed, Created, Deleted }

/// One file a run changed, as its net effect from before the run to the run's last change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunChange {
    pub place_id: PlaceId,
    pub path: String,
    pub kind: RunChangeKind,
    /// The version holding the file's content before the run; `None` for `Created`, and for a file
    /// Ordin did not keep before the run (`not_undoable` is then `FILE_NOT_KEPT_BEFORE_RUN`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before_version_id: Option<FileVersionId>,
    /// `None` when `undo_run` would act on it; else the code saying why it would not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_undoable: Option<String>,
    /// True once `undo_run` has put it back.
    pub undone: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunChanges {
    /// At most `limit`, ordered by place id, then path.
    pub changes: Vec<RunChange>,
    /// Every change of the run, `changes` included.
    pub total: u32,
    /// True when the run reached `RUN_CHANGES_MAX`: some changes were not recorded and `undo_run` refuses.
    pub too_many: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SkippedChange { pub place_id: PlaceId, pub path: String, pub code: String }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RunUndone {
    /// Changed files written back to their content before the run.
    pub restored: u32,
    /// Files the run created, moved to the system bin.
    pub binned: u32,
    /// Files the run deleted, written back.
    pub brought_back: u32,
    /// Changes left as they are, each with its code (FS-UR-6).
    pub skipped: Vec<SkippedChange>,
}

impl FileService {
    /// FS-UR-5. Called by: Ordin Host (X-27), Service API `files.run_changes`.
    pub async fn run_changes(&self, run_id: RunId, limit: u32) -> Result<RunChanges, FileError>;
    /// FS-UR-6. Called by: Ordin Host (X-27, OH-UR-1) only.
    pub async fn undo_run(&self, run_id: RunId) -> Result<RunUndone, FileError>;
}
// FileError gains:
    #[error("FILE_RUN_STILL_WRITING")] RunStillWriting,
    #[error("FILE_RUN_TOO_MANY_CHANGES")] RunTooManyChanges,
```

`FILE_CHANGED_SINCE_RUN` and `FILE_NOT_KEPT_BEFORE_RUN` are per-file codes: they appear in `RunChange.not_undoable` and `SkippedChange.code`, never as a `FileError`.

### Rows

- **FS-UR-1 Each change a run makes is recorded with what was there before** *(amends Internal Logic 6a.2 and 6a.4)*. Every change step 6a.2 attributes to a run (seen by step 5.2, 5.3 or 6a.3, under a path claim or a wide claim), in a place of kind `persons_folder` or `workspace_folder`, also writes a row of `run_file_changes` for `(run_id, place_id, path)`, in the same transaction as the version row when one is written. On the row's first write, before anything else of the change is stored, its `before` is set:
  1. the path has a `file_versions` row → `version`, `before_version_id` = its latest version (the run's own version, if any, is inserted after);
  2. else a `file_index` row for the path existed before this change → `not_kept` (the file was there and Ordin holds no copy of it);
  3. else, when the place's `index_state` is `ready` and the path is within `MAX_FOLDER_DEPTH` and not counted in `index_skipped` → `absent` (the run created it);
  4. else → `not_kept`. When it cannot be told whether the file existed, it is never treated as new, so undo never bins a file the person had.
  Every write, first or later, sets `after_hash` to the file's hash now, or NULL when the file is gone, and `last_seen_at`. A rename the watcher reports as one pair (`Renamed { from }`) is two changes, each recorded by this row before step 15.5 carries the history: `from` gone, the new path new. Under a wide claim, a change to a file with no history writes this row but still no `file_versions` row and no copy (step 6a.2's reason holds: a build would keep a copy of its every output). A run with `RUN_CHANGES_MAX` rows records no further path, logs `warn` `files.run_changes_full` {run_id} once, and its later changes to paths it already holds still update them. Paths compare as in step 6a.2 (ignoring case on macOS and Windows).
- **FS-UR-2 A path tool's edit keeps the file first** *(amends Internal Logic 6a.1; closes plan 14 FU-002)*. `open_agent_write` with `File(path)`, for each place holding the path where the file exists and has no `file_versions` row: when the file is at most `BASELINE_MAX_FILE_BYTES` and not online-only (FS-UR-4), keep its current bytes as version 1 with origin `Person` (steps 6.4, 6.5 and 6.7; nothing is written to the place, no `PlaceChange`) before the claim row is inserted and returned. A file above the limit or online-only is not read, and its change is recorded `not_kept` by FS-UR-1. A failure to keep it → the claim is not opened and the error is returned (the Hook Relay then denies the call, SA-RECON-05), because an edit with no earlier content is what this row exists to prevent.
- **FS-UR-3 The before-run baseline of the granted places** *(new Internal Logic 6b; implements the user decision of 2026-02-20)*. The **baseline places** are the places of kind `persons_folder` or `workspace_folder` named by at least one grant in `granted` (Internal Logic 12.1), whatever its access and grantee.
  1. When `publish_grants` makes a place a baseline place, and for every baseline place once the Workspace Service has published at start, a **baseline walk** of it is queued. Walks run one at a time on a background task, breadth-first within `MAX_PLACE_FILES` and `MAX_FOLDER_DEPTH`, yielding every 500 files; nothing waits for them. A place removed or no longer a baseline place stops its walk.
  2. For each file with no `file_versions` row: skip it when its size is above `BASELINE_MAX_FILE_BYTES`, when it is online-only (FS-UR-4), or when `agent_write_open(place_id, path)` is true (an agent may be writing it; FS-UR-1 then decides); otherwise keep its current bytes as version 1 with origin `Person` (steps 6.4, 6.5 and 6.7, a version with the same hash reused), reading the claim again after the read as step 6a.2 does and discarding the copy when a claim opened meanwhile. Nothing is written in the place and no `PlaceChange` is sent.
  3. While a baseline place is watched, step 5.5 also gives a file with no history that appears or changes outside every claim its version 1 by the rule of 3.2. A change under a claim is FS-UR-1's.
  4. A walk reads its own file errors as a skip of that file and logs `debug` `files.baseline_skip` {place_id, reason} with `reason` one of `too_large`, `online_only`, `claimed`, `unreadable` (never the path). At the end it journals `files_baselined` {place_id, kept, skipped} and logs `info` the same.
  A file a walk has not reached when an agent changes it is recorded `not_kept` by FS-UR-1, and the card says so (SM-UR-4).
- **FS-UR-4 An online-only file is never read to keep it.** A file is online-only when, from one `stat` that does not open it: on macOS `st_flags & MACOS_SF_DATALESS` is non-zero; on Windows its attributes hold `WINDOWS_RECALL_ON_DATA_ACCESS`; on Linux, never. FS-UR-2 and FS-UR-3 test it before reading any byte, because reading such a file makes iCloud Drive or OneDrive download it (plan 14 RISK-001). *(Amended 2026-02-22, user decision "skip online-only files everywhere".)* The index tests it too: an online-only file that appears or changes is not read, hashed or indexed (no `file_versions` row, no `PlaceChange`, no text); it is indexed when a later change shows it downloaded.
- **FS-UR-5 `run_changes(run_id, limit)`.** `limit` outside 1 to 200 → `FileError::Invalid("FILE_LIMIT_INVALID")`. Reads the run's `run_file_changes` rows. A row whose `before` is `absent` and `after_hash` NULL (created, then deleted), or whose `before` is `version` and `after_hash` equals that version's hash (put back as it was), is left out. `kind`: `before` `absent` → `Created`; `after_hash` NULL → `Deleted`; else `Changed`. `undone` = `undone_at` is set. `not_undoable`, for a row not undone: `before` `not_kept` → `FILE_NOT_KEPT_BEFORE_RUN`; the place gone → `FILE_PLACE_NOT_FOUND`; else, read from the disk now, the file's state differs from the row's (`Changed` or `Created`: missing or a hash other than `after_hash`; `Deleted`: a file is there) → `FILE_CHANGED_SINCE_RUN`; else none. `total` counts the rows kept, `too_many` = the run holds `RUN_CHANGES_MAX` rows. Read only; nothing is journalled. Datastore errors → `FILE_DATASTORE_UNAVAILABLE`.
- **FS-UR-6 `undo_run(run_id)`.** A person's action (OH-UR-1); calls for one run run one at a time.
  1. A claim of the run still open (`agent_write_claims` holds a row for `run_id`) → `FILE_RUN_STILL_WRITING`, nothing changed. `too_many` (FS-UR-5) → `FILE_RUN_TOO_MANY_CHANGES`, nothing changed.
  2. The rows FS-UR-5 lists, not undone, in this order — `Created`, then `Changed`, then `Deleted` (so a renamed file's new path is binned before its old path is written back) — each:
     - `not_undoable` set (as FS-UR-5 computes it at this moment) → skipped with that code.
     - `Created` → `move_to_bin(place_id, path)` (step 7.2); `binned` + 1.
     - `Changed` → `write_version(WriteVersion { bytes: the before version's bytes, origin: Person, expected_hash: Some(after_hash) })`; `FILE_CHANGED_MEANWHILE` becomes the skip code `FILE_CHANGED_SINCE_RUN`; `restored` + 1.
     - `Deleted` → `write_version` with the before version's bytes, origin `Person`, `expected_hash` `None`, after checking again that no file is at the path (one there → skip `FILE_CHANGED_SINCE_RUN`); `brought_back` + 1.
     - Any other error of the step for that file (`FILE_VERSION_NOT_FOUND`, `FILE_VERSION_COPY_MISSING`, `FILE_BIN_UNAVAILABLE`, `FILE_WRITE_FAILED`, `FILE_TOO_LARGE`, `FILE_PATH_ESCAPES_PLACE`) → skipped with its code; the other files go on.
     - Done → the row's `undone_at` = now.
  3. The agents' grants are not checked: undo writes as the person, who may write any of their places, and only content that was in the place before the run is written back (plan 14 OA-21, settled here).
  4. Journal `run_undone` {run_id, restored, binned, brought_back, skipped: count}; log `info` the same. No path text, no content.
  Running it again acts only on what is not yet undone, so a second call after a skipped file was dealt with finishes the job.
- **FS-UR-7 Keeping and pruning the record.** `prune_versions(before)` also deletes `run_file_changes` rows whose `last_seen_at` is older than `before`, and keeps every version a remaining row names in `before_version_id` (as it keeps the latest version of a path). A place's removal leaves its rows (FS-UR-5 then reports `FILE_PLACE_NOT_FOUND`).
- **FS-UR-8 Service API command** (*chosen here*; the screens read the list, the undo is the host's, OH-UR-1):

  | Command | Input | Result |
  |---|---|---|
  | `files.run_changes` | `{ "run_id", "limit": u32 }` | `RunChanges` |

### Data Model (Migration 4, SQLite, "create run file changes")

```sql
CREATE TABLE run_file_changes (
    run_id             TEXT NOT NULL,
    place_id           TEXT NOT NULL,                 -- no FK: rows outlive a removed place until pruned
    path               TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 4096),
    before             TEXT NOT NULL CHECK (before IN ('version','absent','not_kept')),
    before_version_id  TEXT,                          -- no FK: FS-UR-7 keeps the version
    after_hash         TEXT CHECK (after_hash IS NULL OR length(after_hash) = 64),
    first_seen_at      TEXT NOT NULL,
    last_seen_at       TEXT NOT NULL,
    undone_at          TEXT,
    PRIMARY KEY (run_id, place_id, path),
    CHECK ((before = 'version') = (before_version_id IS NOT NULL))
);
CREATE INDEX run_file_changes_seen ON run_file_changes (last_seen_at);
CREATE INDEX run_file_changes_version ON run_file_changes (before_version_id);
```

The migration only creates a table and its indexes; rollback is the backup copy of the SQLite file (SA-XC-07), and a build without the table ignores it. No existing table changes. PostgreSQL (agent profile) is unchanged: that shape keeps only `work_folder_files`.

```gherkin
Feature: Undo an agent's changes in a plain folder (FS-UR)

  Scenario: Happy path — edit, create and delete are undone byte for byte (FS-UR-1, FS-UR-6)
    Given place P of kind workspace_folder with "a.md" (versions 1 to 2) and "c.md" (version 1)
    And run R, under a wide claim, changes "a.md", creates "b.md" and deletes "c.md", then ends
    When run_changes(R, 50) is read
    Then it lists "a.md" changed, "b.md" created and "c.md" deleted, each undoable
    When undo_run(R) is called
    Then "a.md" holds version 2's bytes, "b.md" is in the system bin, "c.md" holds version 1's bytes
    And it answers restored 1, binned 1, brought_back 1 and nothing skipped
    And P's folder holds no ".git" and no file it did not hold before R

  Scenario: Happy path — a path tool's edit of a file with no history (FS-UR-2)
    Given "notes.md" in P with no version
    When run R opens a path claim on "notes.md", writes it and settles
    Then "notes.md" has version 1 with origin person holding its earlier bytes and version 2 by R
    And undo_run(R) writes the earlier bytes back

  Scenario: Happy path — a shell's rename of a file with history (FS-UR-1, FU-003)
    Given "old.md" in watched place P with versions 1 to 2
    When run R, under a wide claim, renames it to "new.md" and ends
    Then run_changes(R, 50) lists "old.md" deleted and "new.md" created
    And undo_run(R) bins "new.md" and writes "old.md" back with version 2's bytes

  Scenario: Happy path — the baseline keeps a file before a shell changes it (FS-UR-3)
    Given an agent instance holds a grant on persons_folder place P holding "plan.docx" with no version
    When the baseline walk of P finishes
    Then "plan.docx" has version 1 with origin person
    And a later run's shell edit of it is listed changed and is undoable

  Scenario: Edge case — a file above 50 MiB is not kept (FS-UR-3)
    Given "video.mov" of 60 MiB with no version in baseline place P
    When the baseline walk of P finishes and run R's shell changes it
    Then "video.mov" has no version
    And run_changes(R, 50) lists it changed with not_undoable FILE_NOT_KEPT_BEFORE_RUN

  Scenario: Edge case — an online-only file is not read (FS-UR-4)
    Given "report.pdf" in baseline place P marked online-only by the system
    When the baseline walk of P finishes
    Then no byte of "report.pdf" was read and it has no version

  Scenario: Edge case — the person changed the file after the run (FS-UR-6)
    Given run R changed "a.md" and ended, and the person then saved "a.md" again
    When undo_run(R) is called
    Then "a.md" keeps the person's bytes
    And it answers "a.md" skipped with FILE_CHANGED_SINCE_RUN

  Scenario: Edge case — undo twice (FS-UR-6)
    Given undo_run(R) put back every change
    When undo_run(R) is called again
    Then it answers restored 0, binned 0, brought_back 0 and nothing skipped

  Scenario: Edge case — a file whose existence could not be told is never binned (FS-UR-1)
    Given place P's index is still building
    When run R's shell writes "x.txt" with no version in P and ends
    Then run_changes(R, 50) lists "x.txt" with not_undoable FILE_NOT_KEPT_BEFORE_RUN
    And undo_run(R) leaves "x.txt" where it is

  Scenario: Error path — the run is still writing (FS-UR-6)
    Given run R holds an open wide claim
    When undo_run(R) is called
    Then it fails with FILE_RUN_STILL_WRITING and nothing changes

  Scenario: Error path — too many changes (FS-UR-1, FS-UR-6)
    Given run R's shell created 5,001 files in P
    When run_changes(R, 50) is read
    Then too_many is true
    And undo_run(R) fails with FILE_RUN_TOO_MANY_CHANGES and nothing changes

  Scenario: Error path — a limit outside 1 to 200 (FS-UR-5)
    When run_changes(R, 201) is read
    Then it fails with FILE_LIMIT_INVALID
```

### Error table additions

| Condition | Behaviour | Code | Message (en-GB, `errors-files.ftl`) |
|---|---|---|---|
| A claim of the run is still open | Refused, nothing changed, `Err(retryable)` | `FILE_RUN_STILL_WRITING` (new) | "The agent is still working. Undo its changes when its task has ended." |
| The run reached `RUN_CHANGES_MAX` | Refused, nothing changed, `Err(permanent)` | `FILE_RUN_TOO_MANY_CHANGES` (new) | "The agent changed too many files to undo them here." |
| One file differs from how the run left it | That file skipped; the others go on | `FILE_CHANGED_SINCE_RUN` (new, per file) | "It was changed after the agent finished, so it was left as it is." |
| One file had no copy kept before the run (too large, online only, or not yet reached) | That file skipped; the others go on | `FILE_NOT_KEPT_BEFORE_RUN` (new, per file) | "Ordin didn't keep a copy of it from before the agent changed it." |
| One file's place is no longer in Ordin | That file skipped | `FILE_PLACE_NOT_FOUND` (existing, per file) | (existing) |
| One file's earlier version is no longer kept | That file skipped | `FILE_VERSION_NOT_FOUND`, `FILE_VERSION_COPY_MISSING` (existing, per file) | (existing) |
| The bin is unavailable for a file the run created | That file skipped | `FILE_BIN_UNAVAILABLE` (existing, per file) | (existing) |
| Writing a file back fails | That file skipped | `FILE_WRITE_FAILED` (existing, per file) | (existing) |
| A path claim cannot keep the file first (FS-UR-2) | Claim not opened; the Hook Relay denies the call | the error's own code | — (the relay's deny reason) |
| `limit` outside 1 to 200 | Refused | `FILE_LIMIT_INVALID` (existing) | (existing) |

### Performance, Security, Observability (additions)

- **Performance.** A baseline walk costs about 0.9 ms per small file and 0.69 s per 50 MiB file on the server (plan 14 Phase 1), off every request path; a claim never waits for it, so SA-RECON-05's 1.5 s is unaffected. FS-UR-2 keeps one file of at most 50 MiB inside the claim; the spike's 0.69 s for that size is within 1.5 s. `run_changes` reads at most one run's rows (≤ `RUN_CHANGES_MAX`) by primary-key prefix.
- **Storage.** A baseline keeps a second copy of every file of at most 50 MiB in the granted places (the spike's 20 files of 50 MiB stored 1,000 MiB), shared by hash and bounded by `prune_versions`' retention, which never removes a path's latest version.
- **Security.** Logs and the journal carry ids and counts only, never a path's text beyond the place-relative path already journalled by step 6.8, and never content. Undo writes only bytes the version store already holds for that place and path.

### Gaps

None.

## Amendment 2026-02-28 — The person creates, renames and bins folders, and the screens hear folder changes (FS-FO-1 to FS-FO-9) (Approved)

> **Status:** Approved by the user 2026-02-28 ("approve all, go with your recommendations"; FOLDER_BIN_MAX_FILES kept at 5 000). Source: the user's request of 2026-02-28 (folders under Documents and Knowledge as first-class items: create nested folders, rename them, delete them, drag onto folders, choose a folder when adding, the tree following the disk). The folder "open" item opens the Documents screen at that folder (user decision, 2026-02-28). **derivedFromHld:** 0.78.1. Counterparts: ServiceApi.md SVC-FO-1 to SVC-FO-7 (commands and the `place_changed` event), KnowledgeService.md KS-FO-1 to KS-FO-6 (pages in sub-folders), ScreensModule.md SM-FO-1 to SM-FO-12 (menus, dialogs, tree refresh).
>
> Evidence read: FS-MV-1 to FS-MV-7 above (place rule, path confinement, in-use rule, name-clash rule, history carry); `crates/ordin-files/src/versions.rs:83-90` `writable_kind`; `crates/ordin-files/src/versions.rs:565` `move_to_bin(place_id, path)`, which normalises `path` with `normalise_file` and so takes one file only; `BinTicket { file_version_id, path, place_id }` (one version per ticket); `crates/ordin-files/src/versions.rs:636` `restore_from_bin(&BinTicket)`; `crates/ordin-files/src/watch.rs:1-64,133` (one `notify` watcher per place root, per-path debounce `WATCH_DEBOUNCE`, `subscribe_changes() -> broadcast::Receiver<PlaceChange>`); `crates/ordin-files/src/types.rs:158-182` `PlaceChange { place_id, path, change, observed_at, by_ordin, … }`, `PlaceChangeKind { Created, Modified, Removed, Renamed { from } }`; `crates/ordin-files/src/incoming.rs:68` `import_files(place_id, folder, …)` (import already takes a target folder); *Constants* `MAX_FOLDER_DEPTH` (20).
>
> Every section above stays in force. `move_to_bin` and `restore_from_bin` keep their one-file meaning; folders get their own pair. No schema change: a folder has no row of its own, and the bin record of a folder is the list of its files' version ids, returned to the caller as the ticket.

```rust
pub struct FolderBinTicket {
    pub place_id: PlaceId,
    /// The binned folder, relative to `place_id`, ending with `/`.
    pub path: String,
    /// One ticket per file that was in the folder, each as `move_to_bin` returns it.
    pub files: Vec<BinTicket>,
    /// Every folder under `path` (and `path` itself), so empty folders come back on restore.
    pub folders: Vec<String>,
}

impl FileService {
    /// Creates one folder, and any missing folders above it. Called by: Service API `files.create_folder`.
    pub async fn create_folder(&self, place_id: PlaceId, parent: &str, name: &str) -> Result<FileEntry, FileError>;
    /// Gives a file or a folder a new name in the same folder, keeping its history.
    /// Called by: Service API `files.rename`.
    pub async fn rename_entry(&self, place_id: PlaceId, path: &str, new_name: &str) -> Result<Moved, FileError>;
    /// Moves a folder and everything in it to the system's bin, recording each file's version first.
    /// Called by: Service API `files.move_folder_to_bin`.
    pub async fn move_folder_to_bin(&self, place_id: PlaceId, path: &str) -> Result<FolderBinTicket, FileError>;
    /// Puts a binned folder back, with its files at their recorded versions.
    /// Called by: Service API `files.restore_folder_from_bin`.
    pub async fn restore_folder_from_bin(&self, ticket: &FolderBinTicket) -> Result<FileEntry, FileError>;
}
// FileError gains:
    #[error("FILE_NAME_INVALID")] NameInvalid,
    #[error("FILE_FOLDER_PLACE_REFUSED")] FolderPlaceRefused,
    #[error("FILE_FOLDER_TOO_DEEP")] FolderTooDeep,
    #[error("FILE_FOLDER_TOO_LARGE")] FolderTooLarge { files: u32 },
    #[error("FILE_FOLDER_KEPT")] FolderKept,
```

| Constant | Value | Source |
|---|---|---|
| `FOLDER_BIN_MAX_FILES` | 5 000 files in one binned folder | chosen here (SA-FO-01) |
| `NAME_MAX_BYTES` | 255 bytes (UTF-8) for one name | the common limit of APFS and NTFS |

- **FS-FO-1 Which places.** `create_folder`, `rename_entry` and `move_folder_to_bin` accept a place of kind `persons_folder` or `workspace_folder` whose root holds no `.git` entry, exactly the places FS-MV-1 allows. Any other place is refused as `FILE_FOLDER_PLACE_REFUSED` and nothing changes. A missing place → `FILE_PLACE_NOT_FOUND`.
- **FS-FO-2 A valid name.** `name` and `new_name` are refused as `FILE_NAME_INVALID` when: empty after trimming spaces; longer than `NAME_MAX_BYTES`; containing `/`, `\`, a control character, or any of `< > : " | ? *`; equal to `.` or `..`; ending with a space or a `.`; or, ignoring case and extension, one of Windows' reserved names `CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9`, `LPT1` to `LPT9`. The same rule holds on macOS, so a folder made on one platform opens on the other. A name beginning with `.` is refused too: the tree hides such entries (FS listing rules) and the person would not see what they made.
- **FS-FO-3 Paths and depth.** `parent` and `path` are normalised and confined to the place (step 4.1; `FILE_PATH_ESCAPES_PLACE`). `path` may not be the place's root (`FILE_NAME_INVALID`). A new folder whose depth below the root would exceed `MAX_FOLDER_DEPTH` → `FILE_FOLDER_TOO_DEEP`, nothing created.
- **FS-FO-4 The knowledge folder is kept.** In a `workspace_folder` place, the folder `knowledge/` itself cannot be renamed or binned (`FILE_FOLDER_KEPT`): it is where the Knowledge Service keeps the workspace's pages. Folders under it can be created, renamed and binned like any other.
- **FS-FO-5 Create.** When something with the same name (compared as in step 15.2) is already in `parent` → `FILE_MOVE_NAME_TAKEN { name }`, nothing created. Otherwise the folder and any missing folders of `parent` are created with `std::fs::create_dir_all`, recorded in the recent-writes map, and the `FileEntry` of the new folder is returned (`is_folder: true`, `path` ending with `/`). An operating-system refusal → `FILE_WRITE_FAILED` (retryable).
- **FS-FO-6 Rename.** `rename_entry` is `move_entry` with `to_folder` = the folder `path` is in and the target name = `new_name`, with `on_clash: Ask`: the in-use rule FS-MV-3, the name rule FS-MV-4 (`FILE_MOVE_NAME_TAKEN`), the move FS-MV-5 and history following FS-MV-6 all apply unchanged. A new name equal to the old one returns the entry unchanged; a new name differing only in case is renamed through a temporary name in the same folder, so case-insensitive disks take it. Journal `file_renamed_by_person { place_id, files }` (counts only). Log `info` `file_renamed { place_id, files }`.
- **FS-FO-7 Bin a folder.**
  1. Refused with `FILE_MOVE_IN_USE` when FS-MV-3 holds for any file under `path`.
  2. Count the files under `path`; more than `FOLDER_BIN_MAX_FILES` → `FILE_FOLDER_TOO_LARGE { files }`, nothing moved.
  3. Keep every file under `path` as `move_to_bin` keeps one file (Internal Logic 7.2): its latest version when that holds the bytes on disk, otherwise those bytes as a new version with origin Person. Each file can then be restored as it was, including an edit made outside Ordin.
  4. Move the folder to the system's bin as one item, through the same bin call `move_to_bin` uses. When the system has no bin → `FILE_BIN_UNAVAILABLE` (existing), nothing moved.
  5. Return `FolderBinTicket` with one `BinTicket` per file (its current version) and every folder path under `path`, sorted. The files' history rows stay, as for `move_to_bin`.
  6. Journal `folder_moved_to_bin { place_id, files }`; log `info` `folder_moved_to_bin { place_id, files }`.
- **FS-FO-8 Restore a folder.** When something is at `ticket.path` → `FILE_RESTORE_TARGET_EXISTS` (existing), nothing written. Otherwise every folder of `ticket.folders` is created, then every file is written back with `restore_from_bin`'s steps from its ticket's version. A file whose version copy is gone is skipped and counted; the result is still the folder's `FileEntry`, and the log line `folder_restored { place_id, files, skipped }` carries the count. When every file is skipped → `FILE_VERSION_COPY_MISSING` (existing) and the created folders are removed.
- **FS-FO-9 Folder changes reach subscribers.** Every `PlaceChange` the watcher sends today stays. In addition, when the watcher sees a folder created, removed or renamed (by Ordin or by another app), it sends one `PlaceChange` for the folder itself with `path` ending in `/`; for a renamed folder it also sends `Renamed { from }` for each file under the new path, with `from` under the old path, so the history of each file follows (step 15.5 runs for each, as FS-MV-6 does). The per-path debounce (`WATCH_DEBOUNCE`) applies to each change. A folder rename is recognised inside one batch of ready paths, whatever events the operating system sent: a folder that vanished and a folder that appeared are paired when files under them match by their path below the folder, and any file left over is paired by its bytes (step 5a). On a disk that ignores case, a path whose last name no longer matches the case on disk counts as vanished, so a case-only rename is paired too. Linux, macOS and Windows all report both names of a rename within one batch, so no file-identifier match is needed. When no pair is found the changes are sent as `Removed` and `Created`.

```gherkin
Feature: The person creates, renames and bins folders (FS-FO)

  Scenario: Happy path — a nested folder (FS-FO-5)
    Given workspace folder place P with "designs/"
    When create_folder(P, "designs/", "2026") is called
    Then "designs/2026/" exists on disk and the result is its FileEntry with is_folder true

  Scenario: Error — a name already there (FS-FO-5)
    Given "designs/2026/" in P
    When create_folder(P, "designs/", "2026") is called
    Then it fails with FILE_MOVE_NAME_TAKEN and nothing changes

  Scenario Outline: Error — a name that is not allowed (FS-FO-2)
    When create_folder(P, "", "<name>") is called
    Then it fails with FILE_NAME_INVALID
    Examples:
      | name     |
      | a/b      |
      | ..       |
      | CON      |
      | notes.   |
      | .hidden  |

  Scenario: Error — a linked page (FS-FO-1)
    Given place W of kind working_copy
    When create_folder(W, "", "x") is called
    Then it fails with FILE_FOLDER_PLACE_REFUSED

  Scenario: Error — the knowledge folder (FS-FO-4)
    When rename_entry(P, "knowledge/", "wiki") is called
    Then it fails with FILE_FOLDER_KEPT

  Scenario: Happy path — rename keeps history (FS-FO-6)
    Given "old/a.md" in P with versions 1 to 3
    When rename_entry(P, "old/", "new") is called
    Then versions(P, "new/a.md") lists versions 1 to 3 and "old/" does not exist

  Scenario: Edge — a change of case only (FS-FO-6)
    When rename_entry(P, "notes/", "Notes") is called on a case-insensitive disk
    Then the folder on disk is named "Notes"

  Scenario: Error — an agent is writing inside (FS-FO-7)
    Given run X holds an open write claim on "old/a.md"
    When move_folder_to_bin(P, "old/") is called
    Then it fails with FILE_MOVE_IN_USE naming run X and nothing moves

  Scenario: Happy path — bin and restore a folder (FS-FO-7, FS-FO-8)
    Given "old/a.md", "old/sub/b.md" and the empty folder "old/empty/" in P
    When move_folder_to_bin(P, "old/") is called and its ticket is passed to restore_folder_from_bin
    Then "old/a.md", "old/sub/b.md" and "old/empty/" exist again with their last versions

  Scenario: Error — too many files (FS-FO-7)
    Given 5 001 files under "big/"
    When move_folder_to_bin(P, "big/") is called
    Then it fails with FILE_FOLDER_TOO_LARGE with files 5001

  Scenario: Happy path — another app renames a folder (FS-FO-9)
    Given "old/a.md" in P with versions
    When another app renames "old" to "new"
    Then subscribers receive Renamed { from: "old/" } for "new/" and Renamed { from: "old/a.md" } for "new/a.md"
```

### Error table additions

| Condition | Behaviour | Code | Message (en-GB, `errors-files.ftl`) |
|---|---|---|---|
| A name that is empty, too long, holds a forbidden character, is reserved, or starts with `.` | Refused, nothing changed | `FILE_NAME_INVALID` (new) | "That name can't be used. Choose a name without / \ : * ? \" < > \| and not starting with a dot." |
| A linked page, a code repository, an agent's folder or a worktree | Refused | `FILE_FOLDER_PLACE_REFUSED` (new) | "Folders can't be added, renamed or removed in this place." |
| A new folder deeper than 20 levels | Refused | `FILE_FOLDER_TOO_DEEP` (new) | "That folder would be too deep. Choose a folder nearer the top." |
| More than 5 000 files in a folder sent to the Bin | Refused, nothing moved | `FILE_FOLDER_TOO_LARGE` (new) | "That folder holds { $files } files, too many to move to the Bin from here. Remove it in Finder or File Explorer." |
| Renaming or binning the workspace's `knowledge` folder | Refused | `FILE_FOLDER_KEPT` (new) | "This folder holds the workspace's knowledge pages, so it can't be renamed or removed." |
| Something with that name is already there | Refused | `FILE_MOVE_NAME_TAKEN` (existing) | (existing) |
| An agent's task is writing inside | Refused | `FILE_MOVE_IN_USE` (existing) | (existing) |
| The system has no bin | Refused | `FILE_BIN_UNAVAILABLE` (existing) | (existing) |
| Something is already where the folder is restored | Refused | `FILE_RESTORE_TARGET_EXISTS` (existing) | (existing) |
| Every file's version copy is gone | Refused, created folders removed | `FILE_VERSION_COPY_MISSING` (existing) | (existing) |
| The disk refuses | Nothing changed | `FILE_WRITE_FAILED` (existing, retryable) | (existing) |

- **Assumption SA-FO-01.** `FOLDER_BIN_MAX_FILES` = 5 000 keeps the baseline step (FS-FO-7.3) under about 10 s on a laptop disk; a larger folder is rare in a workspace and the person can still remove it outside Ordin.
- **Security.** Every path is confined to its place (FS-FO-3); logs and the journal carry counts only, never names.
- **Performance.** `create_folder` and `rename_entry` of a folder of up to 200 files answer within 1 s p95; `move_folder_to_bin` of 1 000 files within 5 s p95.

### Gaps

None.

## Amendment 2026-02-28 — Folders of groups and the listing for agents (FS-GR-1 to FS-GR-3) (Approved)

> **Status:** Approved by the user 2026-02-28 ("approved, run /breakdown"). Source: HLD revision 0.81.0, ADR-130. **derivedFromHld:** 0.81.0. Counterparts: WorkspaceService.md WS-GR-1 to WS-GR-13. Evidence read: FS-FO-1 to FS-FO-9 above; `crates/ordin-files/src/folders.rs` (`create_folder`, now indexing the new folder and its parents); `crates/ordin-files/src/paths.rs` (`TEMP_PREFIX`, `is_temp_name`).

```rust
impl FileService {
    /// FS-GR-1
    pub async fn remove_empty_folder(&self, place_id: PlaceId, path: &str) -> Result<(), FileError>;
    /// FS-GR-3
    pub async fn write_listing(&self, place_id: PlaceId, bytes: Vec<u8>) -> Result<(), FileError>;
}
```

- **FS-GR-1 Removing an empty folder.** `remove_empty_folder(place_id, path)`: the place is not a workspace's own folder → `FILE_FOLDER_PLACE_REFUSED`; `path` is `""`, `knowledge` or below it → `FILE_FOLDER_KEPT`; no folder at `path` → `FILE_NOT_FOUND`; the folder holds any entry at all, hidden ones included → `FILE_FOLDER_NOT_EMPTY`. Otherwise the folder is removed from disk (not sent to the system's bin: it is empty), its index row is deleted, the path is marked quiet (FS-FO-3's quiet window), and one folder `PlaceChange { change: Removed, by_ordin: true }` is announced (FS-FO-9).
- **FS-GR-2 A made folder is indexed.** `create_folder` adds the new folder, and each folder it made above it, to the index before it answers, so `list_folder` on an indexed place lists it at once (the watcher is quiet on the path, FS-FO-3).
- **FS-GR-3 The listing file.** `write_listing(place_id, bytes)`: the place is not a workspace's own folder → `FILE_FOLDER_PLACE_REFUSED`; more than 1 MiB → `FILE_TOO_LARGE`. The bytes are written to `<root>/.ordin/groups.md` through a `TEMP_PREFIX` file and a rename, making `.ordin/` when missing. No version is recorded. In a workspace's own folder, the folder `.ordin` at the root and everything below it is never indexed, listed, searched, announced as a `PlaceChange`, offered to a picker or moved by any folder command; an agent granted the place reads it as any file.

| Condition | Result | Code |
|---|---|---|
| The folder still holds something | `Err(permanent)` | `FILE_FOLDER_NOT_EMPTY` |

```gherkin
Feature: Folders of groups (FS-GR)

  Scenario: An empty folder is removed (FS-GR-1)
    Given the empty folder "confluence" in an own folder
    When remove_empty_folder is called for "confluence"
    Then the folder is gone and a PlaceChange Removed for "confluence/" with by_ordin true is announced

  Scenario: Error — a folder with a hidden file (FS-GR-1)
    Given the folder "a" holding only ".DS_Store"
    When remove_empty_folder is called for "a"
    Then the answer is FILE_FOLDER_NOT_EMPTY and the folder stays

  Scenario: A made folder is listed at once (FS-GR-2)
    Given an indexed own folder
    When create_folder is called for "confluence"
    Then list_folder of "" lists "confluence/"

  Scenario: The listing is never listed (FS-GR-3)
    When write_listing is called
    Then ".ordin/groups.md" is on disk and list_folder of "" does not list ".ordin/"
```

Gaps: none.

## Amendment 2026-12-06 — A write claim refuses only while its run is alive (FS-LIVE-1 to FS-LIVE-6) (ADR-132; UX-A99; Approved 2026-12-06)

> **Status:** Approved by the user 2026-12-06 (10 s limit on the start question accepted). Source: the user could not rename or bin the own folder's `other` folder (`FILE_MOVE_IN_USE`, "An agent is working on it. Try again when its task ends.") with no agent running (2026-12-06). **derivedFromHld:** 0.85.0. Counterparts: SessionSupervisor.md `is_live` (existing, line 322); ScreensModule.md SM-LIVE-1; ADR-132.
>
> Evidence read: FS-MV-3; FS-FO-6 step 1 and FS-FO-7 step 1 (rename and bin apply FS-MV-3); Internal Logic 6a steps 4 to 6; `crates/ordin-files/src/moving_entry.rs:216-230` and `:404-430` (`claim_at_or_under`), `crates/ordin-files/src/folders.rs:247-251`, `crates/ordin-files/src/attribution.rs:209-210` ("On an error the claims stay until the next start"), `:254-268` (`close_wide` keeps a row per uncovered place), `:314-335` (`agent_write_open`, `claim_over`); `crates/ordin-files/src/watch.rs:160-172` (`close_left_over` runs only when every rescan succeeded); `crates/ordin-session-supervisor/src/supervisor.rs:913` (`is_live`: queued, running or paused); `crates/ordin-hook-relay/src/ports.rs:84-98` (the Hook Relay already asks `is_live` through a port); `apps/desktop/src/hosts.rs:426-431` (`run_ended` → `agent_run_ended`).
>
> Every section above stays in force; step 6a.2 (who a change is recorded as) is unchanged. Only the power of a claim to refuse is bound to its run.

```rust
/// Whether a run is alive (ADR-132). Set once by the program after the Session Supervisor starts.
#[async_trait::async_trait]
pub trait RunLiveness: Send + Sync {
    /// `SessionSupervisor::is_live`: the run is queued, running or paused.
    fn is_live(&self, run_id: RunId) -> bool;
}
impl FileService {
    /// FS-LIVE-1. Late-bound: until it is set, no run is alive.
    pub fn set_run_liveness(&self, liveness: Arc<dyn RunLiveness>);
}
```

- **FS-LIVE-1 Only a live run's claim refuses.** FS-MV-3 (and through it FS-FO-6 rename and FS-FO-7 bin) refuses with `FILE_MOVE_IN_USE` only for a claim whose `run_id` is alive by `RunLiveness::is_live`. Before `set_run_liveness` is called, no run is alive. `claim_at_or_under` looks past a claim of a run not alive to the next matching claim, so a live run's claim further down is still found.
- **FS-LIVE-2 A claim of a run not alive.** When the check meets one, it logs `info` `files.claim_orphaned` {run_id, place_id} once per run per process, and starts `agent_run_ended(run_id)` in the background, without waiting for it; a failure there is logged as today (`files.claims_left_open`) and changes nothing for the person. The person's move, rename or bin goes ahead in the same call.
- **FS-LIVE-3 Pushes are not held by a run not alive.** `agent_write_open` (step 6a.6, read by the Confluence Adapter to hold automatic pushes) applies FS-LIVE-1 and FS-LIVE-2 in the same way.
- **FS-LIVE-4 Start-up closes place by place.** Step 6a.5 changes: the wide claims the last process left close for each place whose rescan succeeded, whatever happened to the other places; a place whose rescan failed keeps its row (step 6a.4) so its changes still go to a card. Path claims settle as before. By FS-LIVE-1 none of the kept rows refuses anything, since no run survives a restart.
- **FS-LIVE-5 The refusal names the run.** `FILE_MOVE_IN_USE` keeps `by_run` (the live run), so a screen can name the task and offer to stop it (ScreensModule.md SM-LIVE-1). Its sentence is unchanged for callers that cannot name the task. *Amended 2026-12-06 (Approved by the user 2026-12-06):* `by_run` reaches the screen as `ServiceError.held_by_run` (ErrorHandling.md EH-HOLD-1, 2C wire W-HOLD-1).
- **FS-LIVE-6 Wiring.** The program sets the liveness after the Session Supervisor starts, with an adapter over `SessionSupervisor::is_live`, as `crates/ordin-hook-relay/src/ports.rs` does for the Hook Relay.

### Error Table (additions)

| Condition | Result | Code | Sentence |
|---|---|---|---|
| A claim over the path belongs to a run that is not alive | The move, rename or bin goes ahead; the claim is settled in the background | — | — |
| A claim over the path belongs to a live run | Refused, nothing moved (FS-MV-3, unchanged) | `FILE_MOVE_IN_USE` with `by_run` | (existing) |
| Liveness not yet set (during start-up) | Treated as no run alive | — | — |

```gherkin
Feature: A write claim refuses only while its run is alive (FS-LIVE)

  Scenario: Happy path — a claim left by a crashed run does not refuse a rename (FS-LIVE-1, FS-LIVE-2)
    Given a claim of run X over "other/a.md" and run X is not alive
    When rename_entry(own, "other", "Old outputs") is called
    Then the folder is renamed
    And "files.claim_orphaned" is logged once for run X
    And agent_run_ended(X) is started in the background

  Scenario: Error — a live run's claim still refuses (FS-LIVE-1)
    Given a claim of run Y over "other/b.md" and run Y is running
    When move_to_bin is called for the folder "other"
    Then it fails with FILE_MOVE_IN_USE naming run Y and nothing moves

  Scenario: Edge — a dead run's claim does not hide a live one beneath it (FS-LIVE-1)
    Given a wide claim of run X, not alive, and a path claim of run Y, running, over "notes/c.md"
    When move_entry is called for "notes"
    Then it fails with FILE_MOVE_IN_USE naming run Y

  Scenario: Edge — pushes are not held by a run that is gone (FS-LIVE-3)
    Given a claim of run X over "page.md" and run X is not alive
    Then agent_write_open(place, "page.md") is false

  Scenario: Edge — one unreadable place does not keep every claim (FS-LIVE-4)
    Given the last process left wide claims, and places P and Q are watched
    And the rescan of Q fails
    When the service starts
    Then the wide claim closes for P and a row stays for Q
    And no move in Q is refused because of that row

  Scenario: Edge — before liveness is set nothing refuses (FS-LIVE-1)
    Given set_run_liveness has not been called
    When rename_entry is called on a folder under a left-over claim
    Then the folder is renamed
```

### Gaps

None.

## Amendment 2026-12-07 — A file of no known kind that reads as text is shown as text (FS-TXT-1) (user smoke test 2026-12-07; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 (smoke test: "any text file that is not recognised shows blank in the editor e.g. LICENSE"). Amends `preview` (FS-PV-1); adds no command, error or stored value.

- **FS-TXT-1 Text by content.** `preview` of a file whose kind is not a text, HTML, PDF, image, Office or diagram kind (`LICENSE`, `Makefile`, `Dockerfile`, `.env.example`, `.bin`) reads at most `PREVIEW_TEXT_BYTES` from its start. When those bytes hold no NUL byte and are valid UTF-8 (a character cut short at the end of the read allowed), the answer is `Preview::Text { markdown: false, truncated: size > PREVIEW_TEXT_BYTES }`; otherwise `Preview::None`, as before. A diagram file keeps FS-DG-3 to FS-DG-5.

```gherkin
  Scenario: Happy path — LICENSE is shown as text (FS-TXT-1)
    Given a file "LICENSE" holding "Apache License\nVersion 2.0\n"
    When preview is called for it
    Then the answer is Text "Apache License\nVersion 2.0\n", not Markdown, not truncated

  Scenario: Edge — a file of no known kind holding a NUL byte (FS-TXT-1)
    Given a file "Makefile.bin" holding "all:" and a NUL byte
    When preview is called for it
    Then the answer is None
```

## Amendment 2026-12-07 — Coding runs no longer have a worktree (FS-FBR-1) (ADR-136; plan 34 Phase 1; Approved 2026-12-07)

> **Status:** Approved by the user 2026-12-07 ("proceed"). Source: ADR-136, which supersedes ADR-053's worktree per coding task (ProjectService.md PRJ-FBR-1 to PRJ-FBR-14).

- **FS-FBR-1** The Project Service no longer adds places of kind `coding_task_worktree`; a coding run writes in the project's own place, whose change events (`subscribe_changes`) the screens already follow (ScreensModule.md SM-FBR-1). The kind and its rules above stay for places recorded by earlier versions, which the Project Service removes with `remove_place` when it prunes their folders (ProjectService.md PRJ-FBR-11).

### Gaps

None.

## Amendment 2026-12-27 — A new document (FS-ND-1 to FS-ND-4) (UX-A123; Approved)

> **Status:** Approved by the user 2026-12-27. derivedFromHld: 0.99.38 (decision 143, UX-A123). Counterparts: ServiceApi.md SVC-ND-1; ScreensModule.md SM-ND-1 to SM-ND-4. Evidence read: `crates/ordin-files/src/folders.rs`, `paths.rs`; FS-R1-1; FS-FO-1 to FS-FO-5.

- **FS-ND-1** `FileService::create_document(place_id: PlaceId, folder: &str, name: &str) -> Result<FileEntry, FileError>` makes one empty document. The places are those of FS-FO-1, the name is checked by FS-FO-2, and the path and its depth by FS-FO-3.
- **FS-ND-2 Its ending.** An ending is the letters and digits after the last dot, with at least one letter, so "Plan 1.2" has none. A name without an ending gets `.md`; the rule for a valid name is checked before and after that. An ending the index reads as text (`is_text_kind`) is accepted, without regard to case, but for `html`, `htm` and `xhtml`. Any other is refused as `FILE_NEW_KIND_UNSUPPORTED`: an empty file of such a kind cannot be opened by its app. Under `knowledge/` of a workspace's own folder nothing is made (`FILE_FOLDER_KEPT`): a page there is made by the Knowledge Service.
- **FS-ND-3 It never overwrites.** Something of the same name in the folder, compared as in step 15.2, → `FILE_MOVE_NAME_TAKEN`. The file is created with the option that fails when it exists, so two at once make one document and one refusal. It gets its first version with `FileVersionOrigin::Person`, is put into the index, and one `PlaceChange` `Created` is sent, with `by_ordin = false`. A failure after the file was created removes it.
- **FS-ND-4 Line ends (approved by the user 2026-12-27).** When `save_person_edit` saves a document whose ending is accepted by FS-ND-2, other than `md` and `markdown`, and every line of the file on disk ends with `\r\n`, each `\n` it is given is written as `\r\n`. The Service API takes no `\r` in a text, so without this a file made on Windows would change on every line. A file with other or mixed line ends is written as given.

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The ending is of no text document | `Err(permanent)` | `FILE_NEW_KIND_UNSUPPORTED` | the sentence of EH-ND-1 |
| The name is taken | `Err(permanent)` | `FILE_MOVE_NAME_TAKEN` | with `name` |
| The name is not valid | `Err(permanent)` | `FILE_NAME_INVALID` | its sentence |
| The place is not allowed | `Err(permanent)` | `FILE_FOLDER_PLACE_REFUSED` | its sentence |
| The disk refuses | `Err(retryable)` | `FILE_WRITE_FAILED` | its sentence |

Example: `create_document(p, "meetings/", "monday")` → `{ "place_id": p, "path": "meetings/monday.md", "name": "monday.md", "is_folder": false, "kind": "md", "size_bytes": 0, "has_versions": true, … }`.

```gherkin
Feature: A new document (FS-ND-1 to FS-ND-4)
  Scenario: Happy path — a name without an ending
    When create_document is called with "monday"
    Then "monday.md" exists with 0 bytes and one version whose origin is the person
  Scenario: Edge case — two at once
    When create_document is called twice at the same time with "monday"
    Then one answers the entry and the other FILE_MOVE_NAME_TAKEN
  Scenario: Error path — a name that differs in case only
    Given "monday.md" with text in it
    When create_document is called with "Monday.md"
    Then FILE_MOVE_NAME_TAKEN is returned and the text is unchanged
  Scenario: Edge case — a file with the line ends of Windows
    Given "prices.csv" whose lines end with "\r\n"
    When save_person_edit is called with lines that end with "\n"
    Then the lines of the file still end with "\r\n"
  Scenario: Error path — a kind that has no empty form
    When create_document is called with "offer.docx"
    Then FILE_NEW_KIND_UNSUPPORTED is returned and nothing is written
```

- **Security:** the path is confined to its place as in step 4.1; the log holds the place's id and no name.
- **Performance:** under 100 ms at p95 in a place of 10,000 files.

**Gaps:** None.

## Amendment 2027-01-01 — A folder change that could not be recorded is tried again (FS-WR-1 to FS-WR-5) (Approved)

> **Status:** Approved by the user 2027-01-01 ("yes, fix the missed folder changes"). Amends Internal Logic 5.2. Counterpart: AgentFolderManager.md *Internal Logic* 3. Evidence read: `crates/ordin-files/src/watch.rs` (`flush_ready`, `process_batch`), `index.rs` (`index_changed_file`, `rescan_covering`); `crates/ordin-journal/src/datastore.rs` (`SQLITE_BUSY_TIMEOUT`); `crates/ordin-agent-folders/src/manager.rs` (`create`).

Before this amendment a change whose record failed, for example because another writer held the database for longer than its 5 s limit, was logged and then unknown until the next start's rescan.

- **FS-WR-1 Kept and tried again.** When a batch of ready paths of a place fails with `FILE_DATASTORE_UNAVAILABLE`, its paths are kept and recorded later. Any other failure is logged as `watch_failed` and not tried again.
- **FS-WR-2 When.** The first new try is after `WATCH_RETRY_FIRST`; each pause is twice the one before, up to `WATCH_RETRY_LONGEST`. Paths of the same place that become ready meanwhile join the kept ones, so the two halves of a rename stay in one batch; they start the count of tries again and do not change the pause. Other places do not wait for it. `shutdown` makes one last try at once.
- **FS-WR-3 The limit.** After `WATCH_RETRY_TRIES` further tries the paths are dropped. The next start's rescan (step 5.3) finds the change.
- **FS-WR-4 A batch that failed part way.** A new try looks at the disk again and records only what is not recorded. A folder the failed try had already put in the index is still walked as new, so the files in it are found. A folder's own change (FS-FO-9) is sent once. A file that cannot be read, or has just gone, is left out and does not stop the other paths of its batch, as in step 5.3.
- **FS-WR-5 No disk work inside the lock.** The Agent Folder Manager makes an agent's folders before it opens its transaction. It was the one write that kept the database locked while it waited for the disk as an agent was added.

Log events, with no path: `watch_failed` (warn) at the first failure of a batch and not at each try, `watch_recovered {place_id, tries}` (info) when a later try succeeds, `watch_given_up {place_id, tries}` (warn) at the limit.

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The database is busy or cannot be reached while a change is recorded | tried again | `FILE_DATASTORE_UNAVAILABLE` | — (logged; nobody is waiting for an answer) |

Example: another writer holds the database from 10:00:00 to 10:00:07. "rates.md" is saved at 10:00:01. The first try fails at about 10:00:06, the next starts at about 10:00:07, and the change is sent to subscribers then.

```gherkin
Feature: A folder change that could not be recorded (FS-WR-1 to FS-WR-5)
  Scenario: Happy path — the database is free again
    Given another writer holds the database for longer than its 5 s limit
    When a file is saved in a watched folder, and the other writer then ends
    Then the change is recorded and sent without a restart
  Scenario: Edge case — a new folder is recorded and one of its files is not
    When the batch is tried again
    Then every file of the folder is in the index, each Created is sent once, and the folder's own Created is sent once
  Scenario: Error path — the database stays unreachable
    When WATCH_RETRY_TRIES further tries have failed
    Then the paths are dropped and watch_given_up is logged once
```

- **Performance:** at most one try per place and pause; the kept paths are held in memory once each.
- **Security:** nothing new is stored or shown; the log holds the place's id and a count.

**Gaps:** None.
