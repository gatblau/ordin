# SPEC: Team Server

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-22 (added 2026-12-22, ADR-151, decision 128)
> **Mode:** greenfield
> **derivedFromHld:** 0.99.22
> **Crate:** `ordin-team-server` · **Build phase:** 6 · **Programs:** T (ordin server, team profile) · **Build switches:** `team-profile` (core), `team-workspace`, `team-memory`
> **Dependencies:** Remote API, Journal, Service API
>
> **Deprecated 2026-12-28, to be removed** (decision 149, ADR-151 note of 2026-12-28 on sharing through a repository; approved by the user 2026-12-28). A team shares its workspaces, memory and register through a repository. No team has installed a team server. Its code is built and tested until it is removed; nothing new is added.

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

The Team Server is the core of the ordin server's **team profile** (ADR-151 items 6 to 9). It keeps the teams a server hosts, which paired desktops belong to each team and with which role, and the one **publish-and-pull mechanism** every shared function uses: it applies a change set in one transaction, gives it the team's next **team revision**, records Team activity, sends a `team_revision` event to connected members, and answers pulls from a revision. It hosts two functions itself — the shared **workspace** items of server-carried team workspaces (`team-workspace`) and the team's shared **memory facts** (`team-memory`) — both under *later share wins*. It keeps replaced versions and Team activity for 400 days and states backup and restore. The register (RegisterRuntime.md) and knowledge (TeamKnowledgeServer.md) are functions that plug into the same mechanism.

## Approach

The mechanism is written once as `apply_change_set(team, function, change_set)` with a per-function `ConflictPolicy` trait: `LaterShareWins` for workspace, memory and pages, and the Register Runtime's `RefuseOnStaleBase`. Team revisions are a per-team sequence held in `team_revisions` and taken with `SELECT … FOR UPDATE` on the team's row, so revisions are contiguous and every member sees them in one order. Pairings stay the Remote API's (its tables, its key checks, its lock-out); this component adds memberships keyed by `DesktopPairingId`. Store: PostgreSQL through `sqlx`, one schema per function (`team_core`, `team_workspace`, `team_memory`), every row carrying `team_id`. Rejected: *a revision per function* (a desktop would track four cursors per team and the feed would need four orderings); *keeping memberships in the Remote API* (the personal profile has no teams, and the Remote API stays profile-agnostic apart from RAPI-TS-1 to RAPI-TS-4).

Error prefix `TSRV_`.

## Shared Context

### Identifiers (SharedTypes.md ST-TS-1; copied)

```rust
uuid_id!(TeamId, TeamItemId, TeamChangeSetId, TeamInvitationId);
pub struct TeamRevision(pub i64);      // ≥ 1 per team, contiguous
#[serde(rename_all = "snake_case")] pub enum TeamRole { Owner, Member, Reader }
#[serde(rename_all = "snake_case")] pub enum TeamFunction { Workspace, Memory, Knowledge, Register }
pub enum ServerProfileKind { Personal, Agent, Team }   // ST-TS-1 adds Team
```

### Remote API (RemoteApi.md, RAPI-TS-1 to RAPI-TS-4; copied)

```rust
pub enum CallOrigin { PairedDesktop { desktop_pairing_id: DesktopPairingId, computer_name: String }, /* … */ }
impl RemoteApi {
    pub async fn start_pairing(&self) -> Result<PairingOffer, RemoteApiError>;   // code valid 10 minutes
    pub async fn end_pairing(&self, id: DesktopPairingId) -> Result<(), RemoteApiError>;
    pub fn publish_team_event(&self, team_id: TeamId, revision: TeamRevision, function: TeamFunction); // RAPI-TS-2
}
// RAPI-TS-1: on a team-profile server, a pairing code may carry a TeamInvitationId; RAPI-TS-3: the event
// stream of a pairing carries only events of teams it belongs to; RAPI-TS-4: the 10-in-a-minute lock-out is unchanged.
```

### Change set wire shape (also in TeamCarrier.md and RegisterRuntime.md)

```rust
pub struct TeamChangeSet { pub id: TeamChangeSetId, pub function: TeamFunction, pub workspace_id: Option<WorkspaceId>,
    pub author: String /* 1–120, the person's display name as the desktop states it */,
    pub agent: Option<String> /* ≤ 120 */, pub changes: Vec<TeamChange> /* 1–2000 */ }
pub struct TeamChange { pub item_id: TeamItemId, pub item_kind: String /* ^[a-z_]{1,40}$ */,
    pub content: Option<serde_json::Value> /* None = removal */, pub base: Option<TeamRevision>,
    pub file: Option<TeamFileRef> }
pub struct TeamFileRef { pub sha256: Sha256Hex, pub bytes: u64 }
pub struct TeamPullPage { pub items: Vec<TeamPulledItem>, pub revision: TeamRevision, pub next: Option<String> }
pub struct TeamPulledItem { pub item_id: TeamItemId, pub item_kind: String, pub workspace_id: Option<WorkspaceId>,
    pub content: Option<serde_json::Value>, pub revision: TeamRevision, pub author: String, pub at: Timestamp }
```

### Configuration (Configuration.md, CFG-TS-1)

| Variable | Type | Default | Required | Description |
|---|---|---|---|---|
| `ORDIN_TEAM_DATABASE_URL` | string (postgres URL) | — | yes, team profile | PostgreSQL connection; secret read from the file named by `ORDIN_TEAM_DATABASE_URL_FILE` when set |
| `ORDIN_TEAM_RETENTION_DAYS` | u32 | 400 | no | Replaced versions and Team activity kept this long (minimum 30) |
| `ORDIN_TEAM_FILE_STORE` | path | `<data root>/team-files` | no | Content-addressed file store for large shared files |
| `ORDIN_TEAM_MAX_FILE_BYTES` | u64 | the Git carrier's limit (TeamKnowledgeService.md) | no | Largest single shared file |
| `ORDIN_TEAM_BACKUP_DIR` | path | `<data root>/team-backups` | no | Where `setup backup` writes |

## Public Interface

Service API commands, served over the Remote API at `POST /v1/<module>/<verb>` to paired desktops (every command checks membership and role from `CallOrigin::PairedDesktop`):

| Command | Input | Result | Lowest role |
|---|---|---|---|
| `team.mine` | `{}` | `Vec<{ team_id, name, role, functions: Vec<TeamFunction>, revision }>` | any member |
| `team.members` | `{ team_id }` | `Vec<{ desktop_pairing_id, computer_name, display_name, role }>` | reader |
| `team.invite` | `{ team_id, role }` | `{ pairing_line, invitation_id, expires_at }` | owner |
| `team.set_role` | `{ team_id, desktop_pairing_id, role }` | `{}` | owner |
| `team.remove` | `{ team_id, desktop_pairing_id }` | `{}` | owner |
| `team.activity` | `{ team_id, cursor? }` | `Page<ActivityRow>` | reader |
| `team_sync.publish` | `{ team_id, change_set: TeamChangeSet }` | `{ revision, replaced: Vec<TeamItemId> }` | member |
| `team_sync.pull` | `{ team_id, since: TeamRevision, function?, cursor? }` | `TeamPullPage` | reader |
| `team_sync.put_file` | bytes, `{ team_id, sha256 }` | `{}` | member |
| `team_sync.get_file` | `{ team_id, sha256 }` | bytes | reader |
| `team_sync.workspaces` | `{ team_id }` | `Vec<{ workspace_id, name, carrier_state: "active" \| "moved" }>` | reader |
| `team_sync.mark_moved` | `{ team_id, workspace_id, to: String }` | `{}` | owner |
| `team_memory.search` | `{ team_id, workspace_id, query, limit ≤ 50 }` | `Vec<TeamFact { fact, shared_by, shared_at, revision }>` | reader |

Setup commands of the team profile (`ordin-server setup …`, OrdinServer.md SRV-TS-2): `team create NAME`, `team list`, `team invite TEAM --role owner|member|reader` (prints a pairing line), `team set-role TEAM COMPUTER_NAME ROLE`, `team remove TEAM COMPUTER_NAME`, `functions on|off workspace|memory|knowledge|register`, `backup`, `restore FILE`.

```rust
pub trait ConflictPolicy: Send + Sync {
    fn function(&self) -> TeamFunction;
    /// Inside the apply transaction; returns the items replaced, or a refusal that rolls back the whole change set.
    async fn apply(&self, tx: &mut sqlx::PgConnection, team: TeamId, cs: &TeamChangeSet, revision: TeamRevision)
        -> Result<Vec<TeamItemId>, PolicyRefusal>;
}
pub struct PolicyRefusal { pub code: &'static str, pub items: Vec<TeamItemId> }
impl TeamServer {
    pub fn migrations() -> ModuleMigrations;     // module "team_server", postgres only
    pub fn register_function(&self, policy: Arc<dyn ConflictPolicy>);   // Register Runtime, Team Knowledge Server
    pub async fn apply_change_set(&self, team: TeamId, origin: &CallOrigin, cs: TeamChangeSet)
        -> Result<(TeamRevision, Vec<TeamItemId>), TeamServerError>;
    pub async fn role_of(&self, team: TeamId, pairing: DesktopPairingId) -> Result<Option<TeamRole>, TeamServerError>;
}
```

### Example

`team_sync.publish` from a member:
```json
{"team_id":"01940d00-0000-7000-8000-0000000000aa","change_set":{"id":"01940d01-0000-7000-8000-000000000001","function":"workspace","workspace_id":"01940c00-0000-7000-8000-000000000010","author":"Ana (ANA-MBP)","agent":null,
 "changes":[{"item_id":"01940d02-0000-7000-8000-000000000002","item_kind":"knowledge_page","content":{"title":"Release checklist","body":"…"},"base":17,"file":null}]}}
```
Answer: `{"revision":18,"replaced":["01940d02-0000-7000-8000-000000000002"]}` — another member had shared the page at revision 17's successor; the earlier version is kept and listed in Team activity.

## Internal Logic

1. **Start (team profile).** Refuse to start when `ORDIN_TEAM_DATABASE_URL` is unset (`TSRV_DATABASE_NOT_SET`). Run migrations. Register the built-in policies `workspace` (under `team-workspace`) and `memory` (under `team-memory`); the program registers `register` and `knowledge` when their switches are on. A function switched off in the build or by `functions off` answers `TSRV_FUNCTION_OFF`.
2. **Authorise every command.** Read `desktop_pairing_id` from `CallOrigin::PairedDesktop`; look up the membership for `team_id`; no membership → `TSRV_NOT_A_MEMBER` (403, the team's existence is not revealed); role below the command's lowest role → `TSRV_ROLE_REFUSED` (403). Every SQL statement filters by `team_id`.
3. **Invite.** Owner only. Call `RemoteApi::start_pairing`; record `team_invitations { id, team_id, role, pairing_id, expires_at = now + 10 min }`; return the pairing line. When the Remote API reports that pairing completed, add the membership with the invited role. An already-paired desktop accepts an invitation by pairing again; the Remote API's `DESK_` rules apply. An invitation unused after 10 minutes lapses.
4. **Roles.** `team.set_role` and `team.remove` are owner only; the last owner cannot be demoted or removed (`TSRV_LAST_OWNER`). Removing a member closes its event stream for that team within 2 s (RAPI-TS-3).
5. **Apply a change set.** In one PostgreSQL transaction: lock the team's row in `team_revisions`; next revision = current + 1; check the function is on; call the function's `ConflictPolicy::apply`; on `PolicyRefusal` roll back and return its code with the items; else write `team_activity { team_id, revision, function, workspace_id, pairing, author, agent, at, items, replaced }`, commit, then call `RemoteApi::publish_team_event(team, revision, function)`. A change set of more than 2,000 changes or 8 MiB → `TSRV_CHANGE_SET_TOO_LARGE`. A `file` reference whose bytes are not yet in the file store → `TSRV_FILE_MISSING`.
6. **Later share wins (workspace, memory).** For each change: if the item exists, copy the current row into `<schema>.item_versions` with `replaced_at = now` and add its id to `replaced`; write the new content with `revision`. `base` is recorded and never compared. A removal (`content = None`) keeps the item as a tombstone row with the revision, so pulls deliver the removal.
7. **Pull.** Return items of the team whose `revision > since`, ordered by revision then item id, 500 per page, with a cursor; `function` narrows the result. A `since` older than the oldest revision still held returns `TSRV_PULL_TOO_OLD` with the oldest revision; the desktop then pulls from 0 (every current item and tombstone is kept, so a full pull is always complete).
8. **Files.** `put_file` checks the SHA-256 of the bytes against `sha256` (`TSRV_FILE_HASH`) and the size against `ORDIN_TEAM_MAX_FILE_BYTES` (`TSRV_FILE_TOO_LARGE`); stores at `<store>/<team_id>/<sha256>`. `get_file` returns bytes only to members of that team.
9. **Moved workspaces.** `team_sync.mark_moved` sets `carrier_state = moved` and `moved_to`; later `publish` for that workspace → `TSRV_WORKSPACE_MOVED` with `moved_to`; pulls still answer, so a member's desktop learns the move.
10. **Team memory search.** `team_memory.search` matches the query against the team's shared facts for that workspace with PostgreSQL full-text search (`to_tsvector('simple', …)`), returning at most `limit` facts with who shared them and when. The desktop ranks them with its local results (MemoryService.md MS-TS-1).
11. **Retention.** Daily at 03:00 server time: delete rows of `item_versions` and `team_activity` older than `ORDIN_TEAM_RETENTION_DAYS`; an item's current row is never deleted. Delete files no current item or kept version references.
12. **Backup and restore.** `setup backup` writes a `pg_dump --format=custom` of the team schemas and a tar of the file store into `ORDIN_TEAM_BACKUP_DIR`, named with the time and the highest revision of each team; the operator schedules it daily for the 24-hour recovery point. `setup restore FILE` refuses while the server runs, restores both, and on next start every desktop receives `reset` on its event stream and pulls from its last revision; a revision newer than the restored one makes the desktop pull from 0.

## Data Model

```sql
-- module team_server, migration 1 (PostgreSQL)
CREATE SCHEMA team_core;
CREATE TABLE team_core.teams (team_id UUID PRIMARY KEY, name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
  created_at TIMESTAMPTZ NOT NULL, UNIQUE (name));
CREATE TABLE team_core.team_revisions (team_id UUID PRIMARY KEY REFERENCES team_core.teams, revision BIGINT NOT NULL DEFAULT 0 CHECK (revision >= 0));
CREATE TABLE team_core.memberships (team_id UUID NOT NULL REFERENCES team_core.teams, desktop_pairing_id UUID NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('owner','member','reader')), display_name TEXT, joined_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, desktop_pairing_id));
CREATE TABLE team_core.invitations (id UUID PRIMARY KEY, team_id UUID NOT NULL REFERENCES team_core.teams,
  role TEXT NOT NULL CHECK (role IN ('owner','member','reader')), desktop_pairing_id UUID NOT NULL, expires_at TIMESTAMPTZ NOT NULL,
  used_at TIMESTAMPTZ);
CREATE TABLE team_core.functions (function TEXT PRIMARY KEY CHECK (function IN ('workspace','memory','knowledge','register')), enabled BOOLEAN NOT NULL);
CREATE TABLE team_core.activity (team_id UUID NOT NULL, revision BIGINT NOT NULL, function TEXT NOT NULL, workspace_id UUID,
  desktop_pairing_id UUID NOT NULL, author TEXT NOT NULL, agent TEXT, at TIMESTAMPTZ NOT NULL,
  items JSONB NOT NULL, replaced JSONB NOT NULL, PRIMARY KEY (team_id, revision));
CREATE INDEX activity_at ON team_core.activity (at);
CREATE TABLE team_core.files (team_id UUID NOT NULL, sha256 CHAR(64) NOT NULL, bytes BIGINT NOT NULL, stored_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, sha256));

CREATE SCHEMA team_workspace;
CREATE TABLE team_workspace.workspaces (team_id UUID NOT NULL, workspace_id UUID NOT NULL, name TEXT NOT NULL,
  carrier_state TEXT NOT NULL CHECK (carrier_state IN ('active','moved')), moved_to TEXT, PRIMARY KEY (team_id, workspace_id));
CREATE TABLE team_workspace.items (team_id UUID NOT NULL, item_id UUID NOT NULL, workspace_id UUID NOT NULL,
  item_kind TEXT NOT NULL, content JSONB, file_sha256 CHAR(64), revision BIGINT NOT NULL, author TEXT NOT NULL, at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, item_id));
CREATE INDEX items_rev ON team_workspace.items (team_id, revision);
CREATE TABLE team_workspace.item_versions (team_id UUID NOT NULL, item_id UUID NOT NULL, revision BIGINT NOT NULL,
  content JSONB, author TEXT NOT NULL, replaced_at TIMESTAMPTZ NOT NULL, PRIMARY KEY (team_id, item_id, revision));

CREATE SCHEMA team_memory;
-- same three shapes as team_workspace.items and item_versions, item_kind 'memory_fact', plus:
CREATE TABLE team_memory.facts (team_id UUID NOT NULL, item_id UUID NOT NULL, workspace_id UUID NOT NULL,
  content JSONB, search TSVECTOR, revision BIGINT NOT NULL, author TEXT NOT NULL, at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, item_id));
CREATE INDEX facts_search ON team_memory.facts USING GIN (search);
CREATE TABLE team_memory.fact_versions (team_id UUID NOT NULL, item_id UUID NOT NULL, revision BIGINT NOT NULL,
  content JSONB, author TEXT NOT NULL, replaced_at TIMESTAMPTZ NOT NULL, PRIMARY KEY (team_id, item_id, revision));
```

Rollback: new schemas only; forward-only. Retention deletes only replaced versions and activity older than the configured days, never an item's current row.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Database URL not set at start | — (start refused) | `TSRV_DATABASE_NOT_SET` | setup message |
| Caller is not a member of the team (or team unknown) | 403 | `TSRV_NOT_A_MEMBER` | `{"code":"TSRV_NOT_A_MEMBER","message":"…"}` |
| Role below the command's lowest role | 403 | `TSRV_ROLE_REFUSED` | same shape |
| Function switched off | 409 | `TSRV_FUNCTION_OFF` | same shape |
| Last owner demoted or removed | 409 | `TSRV_LAST_OWNER` | same shape |
| Change set over 2,000 changes or 8 MiB | 413 | `TSRV_CHANGE_SET_TOO_LARGE` | same shape |
| Referenced file not uploaded | 409 | `TSRV_FILE_MISSING` | same shape, `sha256` |
| File hash mismatch | 400 | `TSRV_FILE_HASH` | same shape |
| File too large | 413 | `TSRV_FILE_TOO_LARGE` | same shape |
| Publish to a moved workspace | 409 | `TSRV_WORKSPACE_MOVED` | same shape, `moved_to` |
| Pull from a revision no longer held | 410 | `TSRV_PULL_TOO_OLD` | same shape, `oldest` |
| Invitation lapsed | 410 | `TSRV_INVITATION_LAPSED` | same shape |
| Database unavailable | 503 | `TSRV_STORE` | same shape, retryable |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Team Server

  Scenario: Happy path — invite, pair and publish as a member
    Given a team server with team "Platform"
    When the owner invites with role member and a desktop pairs with the printed line
    Then the desktop lists "Platform" with role member
    And its team_sync.publish of a knowledge page returns revision 1

  Scenario: Error path — a reader cannot publish
    Given a desktop with role reader in "Platform"
    When it calls team_sync.publish
    Then the answer is TSRV_ROLE_REFUSED and the team revision is unchanged

  Scenario: Only an owner changes roles
    Given a member calls team.set_role
    Then the answer is TSRV_ROLE_REFUSED

  Scenario Outline: Two teams are separated for every function
    Given teams "Platform" and "Data" on one server and a desktop that belongs only to "Data"
    When it calls <command> naming "Platform"
    Then the answer is TSRV_NOT_A_MEMBER

    Examples:
      | command                  |
      | team_sync.pull           |
      | team_sync.publish        |
      | team_memory.search       |
      | register_shared.read     |
      | team_knowledge.ask       |

  Scenario: Later share wins
    Given members A and B both changed page P from revision 5
    When A publishes and then B publishes
    Then P holds B's content at revision 7, A's content is kept as an earlier version, and Team activity lists the replacement at revision 7

  Scenario: Live feed and catch-up
    Given two connected members
    When one publishes
    Then the other receives team_revision within 5 seconds on a local network
    Given a member disconnected at revision 10 while revisions 11 to 14 were published
    When it reconnects and pulls since 10
    Then it receives every item of revisions 11 to 14

  Scenario: Retention keeps the newest version
    Given an item replaced 401 days ago and not since, and activity 401 days old
    When the daily retention runs
    Then the replaced version and the activity are removed and the item's current row remains

  Scenario: Restore reproduces revision T
    Given a backup taken at revision 20 and later revisions to 25
    When the server is restored from the backup
    Then the team's revision is 20, its items equal those at revision 20, and connected desktops receive reset
```

## Performance / Security / Observability

- **Performance:** `team_sync.publish` of 100 changes under 300 ms p95; a published change reaches a connected member within 5 s on a local network; `team_sync.pull` page of 500 items under 500 ms p95; 50 paired desktops per team, 20 teams per server in the single shape.
- **Security:** every command reached only through the Remote API with a paired desktop key (hashed on the server, TLS 1.3); membership and role checked per call on the server; every query filtered by `team_id`; content is data, never instructions; no administrator rights needed to install, start, pair or update (the `make check` journey runs as an unprivileged user); no organisation identity provider required.
- **Observability:** log fields `team_id`, `function`, `revision`, `desktop_pairing_id`, `correlation_id` (never content). The log events are `team.applied`, `team.change_set_refused`, `team.pull`, `team.retention`, `team.retention_failed`, `team.workspace_moved`, `team.created`, `team.invited`, `team.invitation_refused`, `team.member_joined`, `team.role_set`, `team.member_removed`, `team.store_failed` and `team.remote_api_failed`. It exports no metric and no span: both belong to the agent profile (Metrics.md, Tracing.md).

## Gaps

None.

## Amendment 2026-12-23 — Members tied to their pairings (TS-PG-1 to TS-PG-3) (ADR-151 note of 2026-12-23; Approved)

> Approved by the user 2026-12-23 (plan 48, option b; a removal ends the pairing only at its last team). derivedFromHld: 0.99.24. The Remote API, Identity and the Organisation Profile now keep their tables in this server's PostgreSQL database (RemoteApi.md RAPI-PG-1 to RAPI-PG-5), so a membership can refer to its pairing and a removal ends both together.

- **TS-PG-1 — migration 2 of module `team_server` (PostgreSQL).** It runs after `remote_api` step 1 (registration order, RemoteApi.md RAPI-PG-2). Migration 1 has never been deployed, but is left unchanged so the step stays reviewable on its own:

```sql
-- module team_server, migration 2 (PostgreSQL): "memberships and invitations refer to pairings"
ALTER TABLE team_core.memberships
  ADD CONSTRAINT memberships_pairing_fk FOREIGN KEY (desktop_pairing_id)
  REFERENCES remote_api.desktop_pairings(id) ON DELETE RESTRICT;
ALTER TABLE team_core.invitations
  ADD CONSTRAINT invitations_pairing_fk FOREIGN KEY (desktop_pairing_id)
  REFERENCES remote_api.desktop_pairings(id) ON DELETE RESTRICT;
```

  `ON DELETE RESTRICT`: the Remote API's history pruning (`PruneParticipant`) deletes only `ended` pairings, and a removal ends a pairing only after deleting its last membership (TS-PG-2), so pruning never meets a referenced row; if it does, the prune transaction fails with `RAPI_DATASTORE` and keeps every row. Rollback: forward-only; the step adds two constraints and changes no row.
- **TS-PG-2 — member removal is one transaction.** `remove(team, caller, target)` runs, in one transaction on the shared pool: (1) the last-owner check, as today; (2) `DELETE FROM team_core.memberships WHERE team_id = $1 AND desktop_pairing_id = $2` (none deleted → `TSRV_NOT_A_MEMBER`); (3) `SELECT count(*) FROM team_core.memberships WHERE desktop_pairing_id = $2`; (4) when that count is 0, `RemoteApi::end_pairing_in(&mut tx, target)`, which ends the pairing and deletes its pending code; (5) commit. Any failure in steps 2 to 5 rolls back the whole transaction: the membership and the pairing both stay. After commit, the Remote API's 2 s key-cache reload refuses the desktop's key and ends its stream (RAPI-TS-3). A pairing that still belongs to another team stays paired and loses only this team's events.
- **TS-PG-3 — `setup team remove` reaches this method**, through the control socket when the server runs and in-process otherwise (SRV-TS-2); its output is unchanged.

```gherkin
Feature: Members tied to their pairings (TS-PG)

  Scenario: Happy path — removing a member's only membership ends the pairing
    Given pairing P1 is a member of team T1 only
    When an owner removes P1 from T1
    Then P1's membership is gone, P1's pairing is "ended", and P1's next command answers SVC_UNAUTHENTICATED within 2 s

  Scenario: Edge case — a member of two teams
    Given pairing P1 is a member of teams T1 and T2
    When an owner of T1 removes P1 from T1
    Then P1 stays paired, keeps receiving T2's events, and receives no further event of T1

  Scenario: Error path — a failure halfway keeps both
    Given pairing P1 is a member of team T1 only
    When the removal transaction fails after ending the pairing and before commit
    Then P1's membership of T1 and P1's pairing are both still in place
```

**Gaps:** None.

## Amendment 2026-12-24 — Files, page size, refusal details, start and restore (TS-WR-1 to TS-WR-5) (ADR-151)

> Written 2026-12-24 with the code of the team profile, in the direction code to spec; **approved by the user 2026-12-24**. derivedFromHld: 0.99.24. Each item states what the built Team Server does where the text above was silent or read differently.

- **TS-WR-1 — files.** The bytes of `team_sync.put_file` and `team_sync.get_file` travel as ServiceApi.md SVC-WR-1 states. `ORDIN_TEAM_MAX_FILE_BYTES` above 50 MiB counts as 50 MiB, since no larger file fits a command.
- **TS-WR-2 — a page is bounded by size too.** A pull page ends at 500 items or before the item that would take the contents past 8 MiB (8,388,608 bytes), whichever comes first. A page always holds at least one item, so an item is never left out, and `next` is set whenever more items remain.
- **TS-WR-3 — refusal details.** `oldest`, `moved_to` and `sha256` of the *Error Table* reach the desktop in the fields of 2C wire W-TS-1.
- **TS-WR-4 — start and callers.** `open` takes the program's shared PostgreSQL pool, not a URL (SRV-PG-1). The program's one migration registry runs the Team Server's steps; `open` runs none and only checks the database. A setup command calls with `CallOrigin::LocalScreens`. The answer of `team.invite` leaves `pairing_line` out while the server has no listening address.
- **TS-WR-5 — backup and restore.** The setup command makes the backup itself, whether or not the server runs. It reads the highest revision of each team and the whole database from one snapshot, writes `<name>.dump` and `<name>.files.tar` with mode `0600`, and gives the `.dump` its name last. A restore replaces everything the server's database user owns in the database, in one transaction: it drops every object that user owns outside the system schemas and the extensions, runs the dump, and commits only when the whole dump was read. A failure leaves the database as it was. A backup of an earlier version therefore restores over a newer database, and the next start applies the later migration steps again. `<data root>/run/restored` then holds the time of the restore, which the next start hands to the Remote API (RAPI-WR-7). Backup and restore need the PostgreSQL 18 client programs `pg_dump`, `pg_restore` and `psql` on the server.

```gherkin
Feature: Pages, details and restore (TS-WR)

  Scenario: Happy path — pages of large items
    Given a team whose four items do not fit one page together
    When another member pulls from revision 0 until no cursor is returned
    Then every item arrives once and no page's contents pass 8 MiB unless the page holds one item

  Scenario: Happy path — a backup of an earlier version
    Given a backup made before a migration step was added
    When it is restored into a database that holds that step
    Then the server starts and the backup's teams are listed

  Scenario: Error path — a workspace that moved
    Given a workspace marked as moved to "https://example.com/acme/platform.git"
    When a member publishes to it
    Then the answer is TSRV_WORKSPACE_MOVED with moved_to "https://example.com/acme/platform.git"
```

**Gaps:** None.

## Amendment 2026-12-24 — A kept version keeps its file (TS-RT-1, TS-RT-2) (ADR-151)

> User decision 2026-12-24: a kept earlier version keeps its file. derivedFromHld: 0.99.25. Internal Logic 11 already said so, but the versions table recorded no file, so the rule could not be met.

- **TS-RT-1 — migration 3 of module `team_server` (PostgreSQL).** A replaced version records the file it named. Internal Logic 6 copies `file_sha256` with the rest of the current row.

```sql
-- module team_server, migration 3 (PostgreSQL): "replaced versions record their file"
ALTER TABLE team_workspace.item_versions ADD COLUMN file_sha256 CHAR(64);
```

  Rollback: forward-only; the step adds one column that may be null and changes no row. A version written before this step names no file.
- **TS-RT-2 — which files the daily retention deletes.** A file is deleted when it was stored before the cutoff and neither a current item nor a kept version names it. Versions past the cutoff are deleted first, so a file goes in the same run as the last version that named it. A file stored after the cutoff is kept even when nothing names it, because a file is uploaded before the change set that names it.

```gherkin
Feature: A kept version keeps its file (TS-RT)

  Scenario: Happy path — the file of a kept version
    Given a file stored 500 days ago whose item was replaced today
    When the daily retention runs
    Then the replaced version's file can still be read

  Scenario: Edge case — the version goes, and its file with it
    Given a file stored 500 days ago that only a version replaced 401 days ago names
    When the daily retention runs
    Then the version and the file are both removed

  Scenario: Edge case — an upload waiting for its publish
    Given a file stored today that no item names
    When the daily retention runs
    Then the file is kept
```

**Gaps:** None.

## Amendment 2026-12-24 (2) — A workspace that returns, and what the text left open (TS-WR-6 to TS-WR-13) (ADR-151)

> **Status: Approved by the user 2026-12-25.** derivedFromHld: 0.99.26. TS-WR-6 is new behaviour; the others state what was built where the text above was silent.

- **TS-WR-6 — a workspace that returns.** `to` of `team_sync.mark_moved` is optional. Without it an owner's call sets `carrier_state = active` and `moved_to = NULL`, and the workspace takes changes again. A `publish` never does this.
- **TS-WR-7 — who the caller is.** Every method takes the call's `CallOrigin`. `LocalScreens`, the setup commands on the server's own computer, has the right of an owner.
- **TS-WR-8 — a member's computer name.** `team.members` gives the `computer_name` of the member's pairing record.
- **TS-WR-9 — the activity page.** `team.activity` gives 100 rows a page, newest first, with the fields of `team_core.activity`; `next` is the revision of the last row.
- **TS-WR-10 — a change set without a workspace.** A change set of the function `workspace` or `memory` without `workspace_id` is refused with `SVC_INPUT_INVALID`.
- **TS-WR-11 — a workspace's name.** It is the `name` in the content of the change set's item of kind `description`, and is empty until one arrives.
- **TS-WR-12 — reasons of a refusal.** `PolicyRefusal` carries `reasons`: for each refused item, its id and the rule it breaks.
- **TS-WR-13 — where a workspace went.** `team_sync.workspaces` gives `moved_to` for a workspace whose state is `moved`.

```gherkin
  Scenario: Happy path — an owner brings a workspace back
    Given a workspace marked moved
    When an owner calls team_sync.mark_moved without to
    Then the workspace is active and a member's publish is accepted

  Scenario: Error path — a member brings a workspace back
    Given a workspace marked moved
    When a member calls team_sync.mark_moved without to
    Then the answer is TSRV_ROLE_REFUSED and the workspace stays moved
```

**Gaps:** None.
