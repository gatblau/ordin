# SPEC: Team Carrier

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-22 (added 2026-12-22, ADR-151, decision 128)
> **Mode:** greenfield
> **derivedFromHld:** 0.99.22
> **Crate:** `ordin-team-knowledge` (module `carrier`) · **Build phase:** 8 · **Programs:** D P · **Build switches:** `team-knowledge` (interface and Git carrier), `team-workspace` (team server carrier)
> **Dependencies:** Server Connector (team server carrier only), plus the existing dependencies of the Team Knowledge Service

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

## Purpose

The Team Carrier is the interface through which the Team Knowledge Service and its sync cycle send and receive a team workspace's shared items (ADR-151 item 9). It has two implementations: the **Git carrier**, which is today's team folder behaviour moved behind the interface with no change, and the **team server carrier**, which sends change sets to a team server and receives its feed. Each team workspace has exactly one carrier, shown in its details. The component also moves a workspace between carriers at an owner's request.

## Approach

The interface is shaped by what the sync cycle already does with the team folder — collect what this desktop shares, send it, receive what others shared, report status — not by Git: `share(batch)`, `receive(since)`, `status()`, `wake()`. The Git carrier wraps the existing calls of `team_sync.rs` and `git.rs` one for one, so the Git behaviour (ADR-121, ADR-141: timed fetch, later share wins, one branch, the team folder's files) is unchanged and its existing tests keep passing. The team server carrier maps a `ShareBatch` to one `TeamChangeSet` per function and turns `team_revision` events into an immediate `receive`. One test suite, written against the interface, runs against both implementations (R-146). Rejected: *a separate sync cycle per carrier* (two cycles drift, R-146); *keeping the Git calls direct and adding the server beside them* (the screens and consent would fork).

Error prefix `TCAR_`.

## Shared Context

### Existing ports (crates/ordin-team-knowledge/src/ports.rs; copied)

```rust
#[async_trait::async_trait]
pub trait TeamMemory: Send + Sync {
    async fn export_team(&self, workspace_id: WorkspaceId, cursor: Option<String>) -> Result<TeamExportPage, MemoryError>;
    async fn import_team(&self, workspace_id: WorkspaceId, batch: TeamImportBatch) -> Result<Vec<TeamImportOutcome>, MemoryError>;
    async fn forget_team_fact(&self, workspace_id: WorkspaceId, id: MemoryFactId) -> Result<(), MemoryError>;
    async fn held_for_check(&self, workspace_id: WorkspaceId) -> Result<Vec<MemoryFactId>, MemoryError>;
}
#[async_trait::async_trait]
pub trait TeamPages: Send + Sync {
    async fn export_team_pages(&self, workspace_id: WorkspaceId) -> Result<Vec<TeamPageFile>, KnowledgeError>;
    async fn import_team_page(&self, workspace_id: WorkspaceId, page: TeamPageImport) -> Result<TeamPageImported, KnowledgeError>;
    async fn remove_team_page(&self, workspace_id: WorkspaceId, page_id: KnowledgePageId) -> Result<(), KnowledgeError>;
}
```

### Team server commands (TeamServer.md; copied)

`team_sync.publish { team_id, change_set: TeamChangeSet } → { revision, replaced }`; `team_sync.pull { team_id, since, function?, cursor? } → TeamPullPage`; `team_sync.put_file`, `team_sync.get_file`; `team_sync.workspaces`; `team_sync.mark_moved { team_id, workspace_id, to }`. Event `team_revision { team_id, revision, function }` on the Server Connector's event channel.

```rust
pub struct TeamChangeSet { pub id: TeamChangeSetId, pub function: TeamFunction, pub workspace_id: Option<WorkspaceId>,
    pub author: String, pub agent: Option<String>, pub changes: Vec<TeamChange> }
pub struct TeamChange { pub item_id: TeamItemId, pub item_kind: String, pub content: Option<serde_json::Value>,
    pub base: Option<TeamRevision>, pub file: Option<TeamFileRef> }
pub struct TeamFileRef { pub sha256: Sha256Hex, pub bytes: u64 }
pub struct TeamPullPage { pub items: Vec<TeamPulledItem>, pub revision: TeamRevision, pub next: Option<String> }
```

### Server Connector (ServerConnector.md, SC-TS-1 to SC-TS-3; copied)

`team_servers() -> Vec<TeamServerView>`; `send_command(backend, meta, envelope_json, deadline)`; `upload(backend, team_id, sha256, path)` and `download(backend, team_id, sha256, to)` (SC-TS-2); `ServerEvent::Event { backend, envelope }` with `envelope.kind == "team_revision"` (SC-TS-3).

## Public Interface

```rust
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CarrierRef {
    GitFolder { repository: String /* remote address */, folder: String },
    TeamServer { backend: BackendId, team_id: TeamId, server_name: String },
}
pub struct ShareBatch { pub workspace_id: WorkspaceId, pub items: Vec<SharedItem>, pub author: String, pub agent: Option<String> }
pub struct SharedItem { pub id: TeamItemId, pub kind: SharedItemKind, pub content: Option<serde_json::Value>,
    pub file: Option<std::path::PathBuf>, pub base: Option<CarrierRevision> }
#[serde(rename_all = "snake_case")]
pub enum SharedItemKind { Description, Principles, Agent, Workflow, KnowledgePage, Document, RepositoryAddress,
    Result, Dashboard, Minutes, MemoryFact, ActivityEntry }
pub enum CarrierRevision { Commit(String), Team(TeamRevision) }
pub struct Received { pub items: Vec<ReceivedItem>, pub revision: CarrierRevision, pub replaced: Vec<TeamItemId> }
pub struct ReceivedItem { pub id: TeamItemId, pub kind: SharedItemKind, pub content: Option<serde_json::Value>,
    pub file: Option<std::path::PathBuf>, pub author: String, pub at: Timestamp }
pub struct CarrierStatus { pub last_sent: Option<Timestamp>, pub last_received: Option<Timestamp>,
    pub revision: Option<CarrierRevision>, pub reachable: bool, pub moved_to: Option<CarrierRef> }

#[async_trait::async_trait]
pub trait TeamCarrier: Send + Sync {
    fn carrier_ref(&self) -> CarrierRef;
    async fn share(&self, batch: ShareBatch) -> Result<CarrierRevision, CarrierError>;
    async fn receive(&self, workspace_id: WorkspaceId, since: Option<CarrierRevision>) -> Result<Received, CarrierError>;
    async fn status(&self, workspace_id: WorkspaceId) -> Result<CarrierStatus, CarrierError>;
    /// Returns when the carrier has something new: the Git carrier on its ADR-141 timer, the team server carrier on a feed event.
    async fn wake(&self, workspace_id: WorkspaceId) -> WakeReason;
}
pub enum WakeReason { Timer, Feed { revision: TeamRevision }, Stopped }

impl Carriers {
    pub fn for_workspace(&self, id: WorkspaceId) -> Result<Arc<dyn TeamCarrier>, CarrierError>;
    pub async fn set(&self, id: WorkspaceId, carrier: CarrierRef) -> Result<(), CarrierError>;
    pub async fn move_to(&self, id: WorkspaceId, to: CarrierRef, by_role: TeamRoleOrGitAccess) -> Result<MoveOutcome, CarrierError>;
}
pub enum TeamRoleOrGitAccess { TeamRole(TeamRole), GitWrite(bool) }
pub struct MoveOutcome { pub copied_items: u32, pub new_carrier: CarrierRef }
```

Service API (ServiceApi.md SVC-TS-1): `team.carrier { workspace_id } → CarrierRef`, `team.move { workspace_id, to: CarrierRef } → MoveOutcome`, `team.open_from_server { backend, team_id, workspace_id } → Workspace`.

### Example

`share` on the team server carrier with one knowledge page and one memory fact sends two change sets: `{function: "workspace", changes: [{item_kind: "knowledge_page", …}]}` and `{function: "memory", changes: [{item_kind: "memory_fact", …}]}`, and returns `Team(TeamRevision(19))`, the higher of the two revisions.

## Internal Logic

1. **Choosing a carrier.** A team workspace stores its `CarrierRef` in `team_carriers`. Workspaces shared before this change get `GitFolder` from their existing team-folder settings by migration 1. **Share as a team workspace…** sets it from the person's choice (SM-TS-1).
2. **The sync cycle** (TeamKnowledgeService.md TW-TC-1) calls only `Carriers::for_workspace` and the trait. The consent card, the standing consent (ADR-141 item 7), **Sync with the team now** and **Pause syncing** are unchanged and carrier-agnostic.
3. **Git carrier.** `share` writes the batch through the existing team-folder file writers and commits and pushes as today; `receive` fetches and reads as today; `wake` returns on the ADR-141 timer; `CarrierRevision::Commit`. No behaviour change: the existing team workspace journey tests are the check.
4. **Team server carrier — share.** Upload each item's `file` first (`team_sync.put_file`, skipping hashes the server already holds). Group items: `MemoryFact` → function `memory`; every other kind → `workspace`. Send one `team_sync.publish` per function with a 30 s deadline. `TSRV_WORKSPACE_MOVED` → record `moved_to` and return `TCAR_MOVED`. `TSRV_ROLE_REFUSED` → `TCAR_READ_ONLY`. Connector failures → `TCAR_UNREACHABLE` (retryable); the cycle keeps the batch and retries at the next wake.
5. **Team server carrier — receive.** `team_sync.pull` from the stored revision, paging until `next` is empty; download each referenced file into the workspace's team cache; return the items and the `replaced` list for Team activity. `TSRV_PULL_TOO_OLD` → pull from 0.
6. **Team server carrier — wake.** Return `Feed` when a `team_revision` event for the workspace's team arrives on the Server Connector's channel; also every 15 minutes as a safety timer; `Stopped` on quit.
7. **Move.** Owner only: for a team server, role `owner` on the destination team and, for a Git source, write access to the repository; else `TCAR_NOT_OWNER`. Steps: (a) `receive` everything current from the old carrier; (b) `share` it all to the new carrier as new items (no bases); (c) on the old carrier write a "moved" marker — Git: the file `moved.json` at the team folder's root with the new carrier; team server: `team_sync.mark_moved`; (d) set the workspace's carrier. Any failure before (c) leaves the old carrier in use and returns the error; content on the old carrier is never changed or removed. Other members' desktops see the marker at their next `receive` and switch their `team_carriers` row, then receive from the new carrier from scratch.
8. **Without a team server.** With `team-workspace` off, only `GitFolder` exists, the carrier choice is not shown, and every behaviour is today's.

## Data Model

```sql
-- module team_knowledge, migration (next number of that module) (SQLite)
CREATE TABLE team_carriers (
  workspace_id TEXT PRIMARY KEY,
  carrier TEXT NOT NULL,              -- JSON of CarrierRef
  revision TEXT,                      -- JSON of CarrierRevision last received
  moved_to TEXT,                      -- JSON of CarrierRef when the old carrier is marked moved
  updated_at TEXT NOT NULL
);
-- backfill: one GitFolder row per workspace that has a team folder today
```

Rollback: additive table; the backfill reads existing settings and changes none.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Workspace has no carrier (not a team workspace) | 409 | `TCAR_NOT_TEAM` | `{"code":"TCAR_NOT_TEAM","message":"…"}` |
| Carrier unreachable or timed out | 503 | `TCAR_UNREACHABLE` | same shape, retryable |
| The person's role is reader | 403 | `TCAR_READ_ONLY` | same shape |
| The workspace moved to another carrier | 409 | `TCAR_MOVED` | same shape, `moved_to` |
| Move asked by a non-owner | 403 | `TCAR_NOT_OWNER` | same shape |
| Move destination is the current carrier | 400 | `TCAR_SAME_CARRIER` | same shape |
| Team server carrier asked with `team-workspace` off | 409 | `SVC_NOT_IN_THIS_VERSION` | Service API shape |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Team Carrier

  Scenario Outline: One suite, both carriers
    Given a team workspace carried by <carrier> shared by desktops A and B
    When A shares a knowledge page, an agent, a result and a memory fact
    Then B receives all four with A named as author
    And both desktops show the same screens and the same consent card

    Examples:
      | carrier     |
      | git_folder  |
      | team_server |

  Scenario: Side by side on one desktop
    Given workspace W1 carried by a Git team folder and W2 by a team server on one desktop
    When each shares a page
    Then W1's page is in the team folder and W2's on the team server, and each workspace's details name its carrier

  Scenario: Move from Git to a team server and back
    Given an owner of W1 on Git
    When the owner moves W1 to the team server
    Then the team folder holds moved.json naming the server and is otherwise unchanged
    And every member's desktop carries W1 by the team server after its next sync
    When the owner moves it back to a repository
    Then the server marks W1 moved and members follow at their next sync

  Scenario: Error path — a reader cannot share
    Given a member with role reader on the team server
    When the sync cycle shares
    Then the answer is TCAR_READ_ONLY and nothing is sent

  Scenario: No team server, no change
    Given a build with team-workspace off
    Then the existing team workspace journey tests of ADR-121 and ADR-141 pass unchanged
```

## Performance / Security / Observability

- **Performance:** with a team server, a share reaches other connected members within 5 s on a local network; the Git carrier keeps its ADR-141 timing.
- **Security:** only what the person shares, or what the standing consent covers, is sent; conversations, approvals and the journal are never items; received content is data, never instructions.
- **Observability:** log fields `workspace_id`, `carrier` (`git_folder` | `team_server`), `items`, `revision`; metrics `team_carrier_share_total{carrier,outcome}`, `team_carrier_receive_total{carrier,outcome}`, `team_carrier_moves_total`; spans `carrier.share`, `carrier.receive`, `carrier.move`.

## Gaps

None.
