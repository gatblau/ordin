# SPEC: Register Runtime

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-22 (added 2026-12-22, ADR-151, decision 128); the amendment of 2026-12-23 (application fits, `portfolio` and `matrix` reports) was approved by the user 2026-12-24
> **Mode:** greenfield
> **derivedFromHld:** 0.99.23; the amendment of 2026-12-23: 0.99.25 (decision 129)
> **Crate:** `ordin-register-runtime` · **Build phase:** 7 · **Programs:** T · **Build switch:** `register-runtime`
> **Dependencies:** Team Server, Remote API
>
> **Deprecated 2026-12-28, to be removed** (decision 149, ADR-151 note of 2026-12-28 on sharing through a repository; approved by the user 2026-12-28). The shared register is a folder of a repository (RegisterService.md RGS-GS-1 to RGS-GS-17). Its code is built and tested until it is removed; nothing new is added.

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

The Register Runtime is the **shared architecture register** of each team on a team server (ADR-151 items 2 and 8). It holds the published elements, relations and extra-field declarations of the same core model as the Register Service, in PostgreSQL. It applies a register change set only whole: when any item's base revision differs from its current revision, it refuses the whole change set, changes nothing, and lists the conflicting items. It answers reads and pulls to the team's members, and it never merges.

## Approach

The runtime is a `ConflictPolicy` of the Team Server (`RefuseOnStaleBase`), so publish shares the Team Server's transaction, team revision, Team activity and feed. The register's **shared revision** is the team revision at which the change set was applied, so a pull of the register and a pull of the team use one number. Validation of each change reuses the Register Service's model rules — core types, the relation catalogue, extra-field kinds, parents — compiled from the same constant in `ordin-types`, so a change set the desktop accepted is never refused for model reasons on the server unless the declarations differ. Reads use the same filter grammar, parsed into a typed filter and bound as parameters. Rejected: *server-side merge of non-overlapping fields* (ADR-151: refuse on stale base); *a separate register revision counter* (two numbers for one team would need mapping on every pull).

Error prefix `RRT_`.

## Shared Context

### Model types (SharedTypes.md ST-TS-1; copied from RegisterService.md)

```rust
// crate ordin-types
uuid_id!(RegisterItemId, RegisterChangeId);        // UUIDv7, lower-case hyphenated
pub struct TeamId(pub uuid::Uuid);                  // uuid_id!
pub struct SharedRevision(pub i64);                 // ≥ 1; 0 is never issued

#[serde(rename_all = "snake_case")]
pub enum CoreType { Application, ItComponent, BusinessCapability, Process, Organisation,
    DataObject, Interface, Provider, TechnicalStack, Initiative, Objective, Platform }
#[serde(rename_all = "snake_case")]
pub enum ElementStatus { Active, Archived }
#[serde(rename_all = "snake_case")]
pub enum LifecyclePhaseName { Plan, PhaseIn, Active, PhaseOut, EndOfLife }
pub struct LifecyclePhase { pub phase: LifecyclePhaseName, pub start: chrono::NaiveDate }
#[serde(rename_all = "snake_case")]
pub enum Criticality { None, Low, Medium, High, MissionCritical }          // default None
#[serde(rename_all = "snake_case")]
pub enum RadarRing { None, Adopt, Trial, Assess, Hold }                     // default None
#[serde(rename_all = "snake_case")]
pub enum RadarQuadrant { None, Techniques, Tools, Platforms, LanguagesAndFrameworks } // default None
pub enum MaturityLevel { L0, L1, L2, L3, L4, L5 }   // wire "L0".."L5"
#[serde(rename_all = "snake_case")]
pub enum ExtraFieldKind { String, Enum, Number, Date, Boolean }
pub struct ExtraFieldDecl { pub core_type: CoreType, pub key: FieldKey, pub kind: ExtraFieldKind,
    pub label: String /* 1–80 chars */, pub enum_values: Vec<String> /* 1–50 entries when kind = Enum, else empty */ }
pub struct FieldKey(pub String);                    // ^[a-z][a-z0-9_]{0,39}$
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ExtraValue { String(String) /* ≤ 2000 chars */, Enum(String), Number(f64) /* finite */,
    Date(chrono::NaiveDate), Boolean(bool) }
#[serde(rename_all = "snake_case")]
pub enum DraftState { New, Clean, Edited, Deleted, Conflicting }
#[serde(tag = "source", rename_all = "snake_case")]
pub enum Provenance { Local, Shared, Connector { name: ConnectorName } }
pub struct ConnectorName(pub String);               // ^[a-z][a-z0-9-]{0,31}$
#[serde(rename_all = "snake_case")]
pub enum Tier { Local, Shared }
pub struct Element { pub id: RegisterItemId, pub core_type: CoreType, pub name: String /* 1–200 */,
    pub description: String /* ≤ 20,000 */, pub status: ElementStatus, pub lifecycle: Vec<LifecyclePhase>,
    pub tags: Vec<String> /* ≤ 30, each 1–40 */, pub subtype: Option<String> /* ≤ 80 */,
    pub owner_note: Option<String> /* ≤ 500 */, pub parent: Option<RegisterItemId>,
    pub criticality: Criticality,                    // every type
    pub radar_ring: Option<RadarRing>, pub radar_quadrant: Option<RadarQuadrant>, pub radar_note: Option<String> /* ≤ 2,000 */, // it_component only
    pub maturity_current: Option<MaturityLevel>, pub maturity_target: Option<MaturityLevel>,
    pub maturity_assessed_on: Option<chrono::NaiveDate>, pub maturity_note: Option<String> /* ≤ 2,000 */, // business_capability only
    pub business_fit: Option<FitLevel>, pub technical_fit: Option<FitLevel>,
    pub fit_assessed_on: Option<chrono::NaiveDate>, pub fit_note: Option<String> /* ≤ 2,000 */, // application only
    pub start: Option<chrono::NaiveDate>, pub end: Option<chrono::NaiveDate>, // initiative and objective only; end not before start
    pub extra: std::collections::BTreeMap<FieldKey, ExtraValue>,
    pub external_links: Vec<ExternalLink>, pub provenance: Provenance }
pub struct Relation { pub id: RegisterItemId, pub kind: RelationKind, pub from: RegisterItemId, pub to: RegisterItemId,
    pub description: String /* ≤ 2000 */, pub valid_from: Option<chrono::NaiveDate>, pub valid_to: Option<chrono::NaiveDate>,
    pub extra: std::collections::BTreeMap<FieldKey, ExtraValue>, pub provenance: Provenance }
pub struct RelationKind(pub String);                // a key of RELATION_CATALOGUE
pub struct ExternalLink { pub connector: ConnectorName, pub scope: String /* 1–200 */,
    pub external_id: String /* 1–200 */, pub external_revision: Option<String>, pub exchanged_at: Timestamp }
pub struct ItemMeta { pub state: DraftState, pub base_revision: Option<SharedRevision>, pub version: u32 }
```

`RELATION_CATALOGUE: &[(&str, CoreType, CoreType)]` and `DEPENDENCY_KINDS: &[&str]` live in `ordin-types` beside these types, so the desktop and the server check the same catalogue of 26 rows, copied from the table in RegisterService.md *Shared Context* (that table is the single statement of it; the first 12 rows are `supports` application → business_capability, `uses` application → it_component, `provided_by` and `consumed_by` interface → application, `owns` organisation → application, `changes` initiative → application and initiative → it_component, `contributes_to` initiative → objective, `replaces` and `depends_on` for application → application and it_component → it_component), including the dependency kinds `depends_on`, `uses` and `consumed_by` that the dependency reports follow (RegisterService.md *Shared Context*; `consumed_by` runs from the consuming application to the interface, settled 22 Dec 2026, user decision). A `parent` is allowed on `business_capability` and `organisation` only, to an element of the same type.

```rust
pub struct RegisterChangeSet { pub id: RegisterChangeId, pub author: String /* 1–120 */, pub agent: Option<String>,
    pub message: String /* 1–500 */, pub changes: Vec<RegisterChange> /* 1–2000 */ }
#[serde(tag = "op", rename_all = "snake_case")]
pub enum RegisterChange {
    UpsertElement { element: Element, base: Option<SharedRevision> },   // None = new
    UpsertRelation { relation: Relation, base: Option<SharedRevision> },
    Delete { id: RegisterItemId, base: SharedRevision },
    DeclareField { decl: ExtraFieldDecl, base: Option<SharedRevision> } }
```

### Team Server (TeamServer.md; copied)

```rust
pub trait ConflictPolicy: Send + Sync {
    fn function(&self) -> TeamFunction;      // TeamFunction::Register
    async fn apply(&self, tx: &mut sqlx::PgConnection, team: TeamId, cs: &TeamChangeSet, revision: TeamRevision)
        -> Result<Vec<TeamItemId>, PolicyRefusal>;
}
pub struct PolicyRefusal { pub code: &'static str, pub items: Vec<TeamItemId> }
impl TeamServer {
    pub fn register_function(&self, policy: Arc<dyn ConflictPolicy>);
    pub async fn apply_change_set(&self, team: TeamId, origin: &CallOrigin, cs: TeamChangeSet)
        -> Result<(TeamRevision, Vec<TeamItemId>), TeamServerError>;
    pub async fn role_of(&self, team: TeamId, pairing: DesktopPairingId) -> Result<Option<TeamRole>, TeamServerError>;
}
```

A `RegisterChangeSet` travels inside a `TeamChangeSet` with `function = register`, one `TeamChange` per `RegisterChange` (`item_kind` = `element`, `relation`, `delete` or `field_decl`, `content` = the JSON of the change, `base` = its base).

## Public Interface

| Command (Remote API) | Input | Result | Lowest role |
|---|---|---|---|
| `register_shared.publish` | `{ team_id, change_set: RegisterChangeSet }` | `{ revision: SharedRevision }`, or 409 `RRT_STALE_BASE { conflicts }` | member |
| `register_shared.pull` | `{ team_id, since: SharedRevision, cursor? }` | `{ items: Vec<SharedItem>, revision, next? }` | reader |
| `register_shared.read` | `{ team_id, request: RegisterRead }` | `RegisterReadAnswer` (always with `tier: "shared"` and `revision`) | reader |

`RegisterRead` is one of `Search(SearchRequest)`, `Get { id }`, `Neighbours(NeighboursRequest)`, `History { id, from?, to? }`, `Report(ReportRequest)`, with the same fields and limits as RegisterService.md (depth 1–3, 500-row cap, 10 filters, page ≤ 200). `Report` accepts all ten report keys of RegisterService.md with the same parameters and limits (`dependency_impact` 6 steps and 2,000 rows; the other new reports 2,000 rows); a parameter problem is `RGS_REPORT_PARAM`.

```rust
impl RegisterRuntime {
    pub fn migrations() -> ModuleMigrations;      // module "register_runtime", postgres only
    pub fn new(pool: sqlx::PgPool, team: Arc<TeamServer>) -> RegisterRuntime;
    pub fn policy(&self) -> Arc<dyn ConflictPolicy>;
}
```

### Example

Two changes, one stale:
```json
{"team_id":"01940d00-0000-7000-8000-0000000000aa","change_set":{"id":"01940e00-0000-7000-8000-000000000001","author":"Ana (ANA-MBP)","agent":null,"message":"Add payments landscape",
 "changes":[{"op":"upsert_element","element":{"id":"01940c2e-7a51-7c3a-9a0e-2f1b4c5d6e70","core_type":"application","name":"Payments API","status":"active"},"base":40},
            {"op":"upsert_element","element":{"id":"01940c2e-9c22-7000-8a00-000000000002","core_type":"it_component","name":"PostgreSQL 16","status":"active"},"base":null}]}}
```
Payments API is at revision 41 on the server → `409 {"code":"RRT_STALE_BASE","conflicts":["01940c2e-7a51-7c3a-9a0e-2f1b4c5d6e70"]}`; nothing is written and the team revision is unchanged.

## Internal Logic

1. **Authorise.** The Team Server checks membership and role (TeamServer.md step 2); the register function off → `TSRV_FUNCTION_OFF`.
2. **Validate the whole change set before any write.** For each change: the model rules of RegisterService.md steps 5 and 6 against the team's current declarations and the change set's own `DeclareField` changes (`RRT_INVALID` with the item ids and their `RGS_` reason). A relation whose kind is not allowed for its two end types → reason `RGS_RELATION_NOT_ALLOWED`, and one that breaks a cardinality rule of the table, counted over the shared register and the change set together → reason `RGS_RELATION_CARDINALITY`. A relation whose end is neither in the shared register nor in the same change set → `RRT_RELATION_END_MISSING`. Any failure refuses the whole change set.
3. **Check every base in the transaction.** Inside the Team Server's transaction, `SELECT revision FROM register_runtime.items WHERE team_id = $1 AND id = ANY($2) FOR UPDATE`. A change with `base = None` whose id already exists, or with a base differing from the current revision, or a `Delete` of an unknown id, is a conflict. Any conflict → `PolicyRefusal { code: "RRT_STALE_BASE", items }`; the Team Server rolls back.
4. **Apply.** Write each item with `revision` = the new team revision and `at` = the apply time; copy the previous row to `item_versions` with its own `at` as `recorded_at` and the apply time as `replaced_at`, so each version has a recorded interval (RegisterService.md step 9) for the reports that read a past date; a delete keeps a tombstone with `deleted = true`. Relations deleted with an element are tombstoned in the same transaction.
5. **Pull.** Items of the team with `revision > since`, ordered by revision then id, 500 per page, with tombstones.
6. **Read.** As RegisterService.md steps 8, 9 and 15 (all twelve reports, including `portfolio` and `matrix`; the planning-view fields, the fits among them, read from `body`) over the team's rows, excluding tombstones, using PostgreSQL full-text search for `text` and a recursive CTE for neighbours (`LIMIT 501`, `truncated`). Every answer carries `tier = shared` and the team's current revision.
7. **Retention.** The Team Server's daily retention removes `item_versions` older than its retention days; the shared register's current rows and tombstones are never removed.

## Data Model

```sql
-- module register_runtime, migration 1 (PostgreSQL)
CREATE SCHEMA register_runtime;
CREATE TABLE register_runtime.items (
  team_id UUID NOT NULL, id UUID NOT NULL,
  item_kind TEXT NOT NULL CHECK (item_kind IN ('element','relation','field_decl')),
  core_type TEXT, rel_kind TEXT, rel_from UUID, rel_to UUID,
  body JSONB NOT NULL, search TSVECTOR,
  revision BIGINT NOT NULL CHECK (revision >= 1), deleted BOOLEAN NOT NULL DEFAULT FALSE,
  author TEXT NOT NULL, agent TEXT, at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id)
);
CREATE INDEX rr_items_rev ON register_runtime.items (team_id, revision);
CREATE INDEX rr_items_type ON register_runtime.items (team_id, core_type) WHERE NOT deleted;
CREATE INDEX rr_items_from ON register_runtime.items (team_id, rel_from, rel_kind) WHERE item_kind = 'relation';
CREATE INDEX rr_items_to ON register_runtime.items (team_id, rel_to, rel_kind) WHERE item_kind = 'relation';
CREATE INDEX rr_items_search ON register_runtime.items USING GIN (search);
CREATE TABLE register_runtime.item_versions (
  team_id UUID NOT NULL, id UUID NOT NULL, revision BIGINT NOT NULL, body JSONB NOT NULL,
  deleted BOOLEAN NOT NULL, recorded_at TIMESTAMPTZ NOT NULL, replaced_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id, revision)
);
```

The planning-view fields (criticality, radar, maturity, the application fits, `start` and `end`) are read from `body` and have no column here; `recorded_at` gives each past version its recorded interval, which the `radar` and `maturity_gap` reports read. Rollback: new schema only; forward-only.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Any item's base revision stale, or new id already present, or delete of unknown id | 409 | `RRT_STALE_BASE` | `{"code":"RRT_STALE_BASE","conflicts":[…]}` |
| A change breaks the model rules | 400 | `RRT_INVALID` | `{"code":"RRT_INVALID","items":[{"id":…,"reason":"RGS_UNKNOWN_FIELD"}]}` |
| A relation end is missing | 400 | `RRT_RELATION_END_MISSING` | same shape |
| Read of an unknown id | 404 | `RRT_NOT_FOUND` | same shape |
| Caller not a member / role too low | 403 | `TSRV_NOT_A_MEMBER` / `TSRV_ROLE_REFUSED` | as Team Server |
| Database unavailable | 503 | `TSRV_STORE` | retryable |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Register Runtime

  Scenario: Happy path — publish applies all changes at one revision
    Given team "Platform" at revision 40
    When a member publishes three new elements and a relation between two of them
    Then the answer is revision 41 and all four items read back at revision 41

  Scenario: Error path — one stale base refuses the whole change set
    Given element E at revision 41
    When a member publishes E with base 40 and a new element F
    Then the answer is RRT_STALE_BASE listing E, F does not exist, and the team revision is 41

  Scenario: Edge case — a reader's publish is refused
    When a reader publishes
    Then the answer is TSRV_ROLE_REFUSED

  Scenario: A pull returns tombstones
    Given element E deleted at revision 45
    When a member pulls since 44
    Then E is returned with deleted true at revision 45

  Scenario: A planning report on the shared tier
    Given team "Platform" with application A that depends_on B, and A of criticality mission_critical
    When a member asks the dependency_impact report for A
    Then B is listed downstream and marked a single point of failure, and the answer carries tier "shared" and the current revision

  Scenario Outline: The shared tier checks the same catalogue
    When a member publishes a relation of kind <kind> from a <from_type> to a <to_type>
    Then the outcome is <outcome>

    Examples:
      | kind     | from_type       | to_type      | outcome                                            |
      | supports | application     | process      | accepted                                           |
      | provides | provider        | it_component | accepted                                           |
      | groups   | technical_stack | it_component | accepted                                           |
      | carries  | interface       | data_object  | accepted                                           |
      | owns     | application     | organisation | RRT_INVALID with reason RGS_RELATION_NOT_ALLOWED   |

  Scenario: Error path — a change with a maturity score outside L0 to L5 is refused
    When a member publishes a business capability with maturity_current "L6"
    Then the answer is RRT_INVALID naming that item with reason RGS_CORE_FIELD_VALUE, and the team revision is unchanged

  Scenario: Error path — a change with a fit outside its values is refused
    When a member publishes an application with business_fit "good"
    Then the answer is RRT_INVALID naming that item with reason RGS_CORE_FIELD_VALUE, and the team revision is unchanged

  Scenario: Every read states its tier and revision
    When a member searches the shared register
    Then the answer carries tier "shared" and the current revision
```

## Performance / Security / Observability

- **Performance:** search and depth-1 neighbours over 5,000 elements and 20,000 relations under 500 ms p95 on a local network (A-77); publish of 500 changes under 1 s p95.
- **Security:** only through the Remote API and the Team Server's membership checks; filters parsed and bound as parameters; element text is untrusted content.
- **Observability:** log fields `team_id`, `revision`, `items`, `conflicts`; spans `register_runtime.apply`, `register_runtime.read`. It exports no metric: metrics belong to the agent profile (Metrics.md).

## Gaps

None. (G-RGS-2 of RegisterService.md, the direction of `consumed_by`, was settled by the user on 22 Dec 2026 and applies to the shared tier's `dependency_impact` report as to the local one.)

## Amendment 2026-12-24 — What the text left open (RRT-WR-1 to RRT-WR-6) (ADR-151)

> **Status: Approved by the user 2026-12-25.** derivedFromHld: 0.99.26. These assertions state what was built where the text above was silent; none changes what it says.

- **RRT-WR-1 — the message** of a register change set, 1 to 500 characters, is checked at the Service API and not kept.
- **RRT-WR-2 — one item twice.** A change set that names an item twice is refused with `SVC_INPUT_INVALID`: it cannot be read as one change for each item.
- **RRT-WR-3 — history.** The `version` of a history row is the shared revision that wrote it.
- **RRT-WR-4 — `RegisterReadAnswer { tier, revision, answer }`.** `tier` is always `shared`. `answer` has the shape the local tier gives for the same read.
- **RRT-WR-5 — a deleted item in a pull** is a `delete` change at the revision that deleted it. There is no separate `deleted` field.
- **RRT-WR-6 — an item keeps its kind.** A relation or a field declaration written to the id of an item of another kind is refused with `RRT_INVALID` and `RGS_NOT_FOUND` for that item. An element there is refused with `RGS_CORE_FIELD_NOT_FOR_TYPE`. Without this one member could leave a row no other member can read.

**Gaps:** None.

## Amendment 2026-12-26 — Planning records on the shared tier (RRT-TP-1 to RRT-TP-6) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-26. derivedFromHld: 0.99.30 (decision 133, ADR-151 note of 2026-12-26 on targets and patterns). Types: SharedTypes.md ST-TP-1. Counterpart: RegisterService.md RGS-TP-1 to RGS-TP-14.

A **planning record** is one of six kinds, `target`, `target_line`, `pattern`, `pattern_role`, `pattern_following` and `pattern_exception`, each with its own id. Its parent is a line's target, a role's or following's pattern, or an exception's following.

- **RRT-TP-1 Publish.** A change set may hold `{ op: "upsert_planning", record, base }`; its `TeamChange` has `item_kind` = `planning`. A `delete` whose id is a planning record deletes that record. Planning records are applied in the same transaction, at the same revision and with the same refusal on a stale base as elements. A planning record written to the id of an element, relation or declaration, or the reverse, or to a record of another kind → `RRT_INVALID` with `RGS_NOT_FOUND`.
- **RRT-TP-2 Checks.** Before any write, over the shared register and the change set together: the field, reference, line, stage, duplicate and limit rules of RegisterService.md RGS-TP-3 to RGS-TP-5 and RGS-TP-13, run by the same code. Each failure is `RRT_INVALID` with the record's id and its `RGS_` reason. A reference to a tombstoned item is accepted, as the desktop accepts one deleted later. A set that deletes a record and leaves a live child → `RRT_INVALID` with `RGS_PLANNING_REFERENCE` for the child.
- **RRT-TP-3 An agreed target is fixed here too.** When the stored target is `agreed` and the set does not change the target itself, a line of it added, deleted or changed in a field RGS-TP-7 fixes → `RRT_INVALID` with `RGS_TARGET_AGREED` for the line. This stops an older draft from changing a target agreed since. The server cannot tell a person from an agent; RGS-TP-6 is the desktop's rule, and the publish card is the person's check.
- **RRT-TP-4 `register_shared.pull_planning`** `{ team_id, since: SharedRevision, until: SharedRevision, cursor? }` → `{ items: Vec<SharedItem>, revision, next? }`, lowest role reader. It returns the planning records with `since < revision ≤ until`, tombstones as `delete` changes, ordered by revision then id. A page ends at 500 records or before 4 MiB of record JSON, whichever comes first, and always holds at least one record. `until` before `since` → `SVC_INPUT_INVALID`.
- **RRT-TP-5 Older desktops.** `register_shared.pull` is unchanged and never returns a planning record, so a desktop built before this amendment pulls every element and relation as before. It stores a relation of catalogue rows 27 to 30 as it does any other. Its `changes` report on the shared tier may list planning records as rows.
- **RRT-TP-6 Read.** `RegisterRead` gains `list_planning(ListPlanning)` and `get_planning { id }`; `history` takes a planning record's id; `report` takes `target_gap`, `pattern_check` and `roadmap` with `target`. Answers have the local tier's shape with `meta: null`. The `changes` report lists planning records with their kind in `item_kind`. *Today* is the server's date in UTC.

```sql
-- module register_runtime, migration 2 (PostgreSQL). Additive: no existing table changes.
CREATE TABLE register_runtime.planning (
  team_id UUID NOT NULL, id UUID NOT NULL,
  record_kind TEXT NOT NULL CHECK (record_kind IN ('target','target_line','pattern','pattern_role','pattern_following','pattern_exception','pattern_link')),  -- pattern_link: DM-RG-3
  parent_id UUID, subject_id UUID,
  body JSONB NOT NULL,
  revision BIGINT NOT NULL CHECK (revision >= 1), deleted BOOLEAN NOT NULL DEFAULT FALSE,
  author TEXT NOT NULL, agent TEXT, at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id),
  CHECK ((record_kind IN ('target','pattern')) = (parent_id IS NULL))
);
CREATE INDEX rr_planning_rev ON register_runtime.planning (team_id, revision);
CREATE INDEX rr_planning_parent ON register_runtime.planning (team_id, parent_id) WHERE NOT deleted;
CREATE INDEX rr_planning_kind ON register_runtime.planning (team_id, record_kind) WHERE NOT deleted;
CREATE TABLE register_runtime.planning_versions (
  team_id UUID NOT NULL, id UUID NOT NULL, revision BIGINT NOT NULL, body JSONB NOT NULL,
  deleted BOOLEAN NOT NULL, recorded_at TIMESTAMPTZ NOT NULL, replaced_at TIMESTAMPTZ NOT NULL,
  PRIMARY KEY (team_id, id, revision)
);
```

Retention follows *Internal Logic* 7: versions go, current rows and tombstones stay. Rollback: forward-only and additive.

| Condition | Status | Code | Response Body |
|---|---|---|---|
| A planning record breaks a rule | 400 | `RRT_INVALID` | `{"code":"RRT_INVALID","items":[{"id":…,"reason":"RGS_STAGE_DATE"}]}` |
| A planning record's base is stale | 409 | `RRT_STALE_BASE` | `{"code":"RRT_STALE_BASE","conflicts":[…]}` |
| Read of an unknown planning record | 404 | `RRT_NOT_FOUND` | same shape |

```gherkin
Feature: Planning records on the shared tier (RRT-TP-1 to RRT-TP-6)

  Scenario: Happy path — two people edit two lines
    Given a draft target with lines L1 and L2 at revision 40
    When Ana publishes a change to L1 and then Ben publishes a change to L2, both from revision 40
    Then both are published, at revisions 41 and 42

  Scenario: Error path — two people edit one line
    Given a draft target with line L1 at revision 40
    When Ana and then Ben publish a change to L1, both from revision 40
    Then Ben's answer is RRT_STALE_BASE listing L1 and nothing of his set is written

  Scenario: Error path — a target agreed meanwhile
    Given a target set to agreed at revision 41
    When a member who last pulled at 40 publishes a new line for it
    Then the answer is RRT_INVALID with RGS_TARGET_AGREED for that line

  Scenario: Edge case — an older desktop pulls
    Given a team register with elements, relations and a target
    When a desktop asks register_shared.pull from 0
    Then it receives every element and relation and no planning record

  Scenario: Edge case — a page of long records
    Given 500 patterns with descriptions of 20,000 characters
    When they are pulled
    Then no page holds more than 4 MiB of record JSON and all 500 arrive

  Scenario: Reports agree on both tiers
    Given the same fixture on the local and the shared tier
    Then target_gap, pattern_check and roadmap with a target give the same figures for the same date

  Scenario: A reader cannot publish a target
    When a reader publishes a target
    Then the answer is TSRV_ROLE_REFUSED
```

- **Performance:** `target_gap` for a target of 500 lines over 5,000 elements and 20,000 relations under 1 s p95 on a local network.
- **Security:** the Team Server's membership and role checks come first; every query names `team_id`; ids and values are bound as parameters.
- **Observability:** the existing log fields, with `planning_items`; span `register_runtime.pull_planning`.

**Gaps:** None.

## Amendment 2026-12-26 — Connections, target picture and order on the shared tier (RRT-TP-7, RRT-TP-8) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-26. derivedFromHld: 0.99.31 (decision 134, ADR-151 note of 2026-12-26 on pictures, files and order). Types: SharedTypes.md ST-TP-3 and ST-TP-4. Counterpart: RegisterService.md RGS-TP-15 to RGS-TP-18.

- **RRT-TP-7 Connections and order.** `pattern_link` is a seventh kind of planning record under RRT-TP-1 to RRT-TP-6, with its pattern as parent. RRT-TP-2 also runs the rules of RGS-TP-15, and the circle rule of RGS-TP-16 over the shared register and the change set together, so two members who each publish half of a circle cannot make one: the second gets `RRT_INVALID` with `RGS_WAITS_LOOP` for its relation. Deleting an initiative deletes its `waits_for` relations as any other.
- **RRT-TP-8 Report and restored items.** `report` takes `target_view`, and `roadmap` returns `waits_for`, each with the local tier's figures for the same date. A change set that writes an item deleted here, with `base` equal to the revision of that deletion, brings it back at the new revision; with an older or no `base` → `RRT_STALE_BASE`.

The kind list of `register_runtime.planning` above holds `pattern_link` (DatabaseMigrations.md DM-RG-3).

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Initiatives would wait for each other in a circle | 400 | `RRT_INVALID` | `{"code":"RRT_INVALID","items":[{"id":…,"reason":"RGS_WAITS_LOOP"}]}` |
| A deleted item written with another base | 409 | `RRT_STALE_BASE` | `{"code":"RRT_STALE_BASE","conflicts":[…]}` |

```gherkin
Feature: Connections and order on the shared tier (RRT-TP-7, RRT-TP-8)
  Scenario: Happy path — a pattern with its connections
    Given a pattern with two roles and a link, all new
    When they are published in one change set
    Then another member's pull brings all four records
  Scenario: Edge case — an item comes back
    Given an element deleted at revision 50
    When it is published with base 50
    Then it is live at revision 51
  Scenario: Error path — two halves of a circle
    Given Ana publishes "A waits for B"
    When Ben, who last pulled before that, publishes "B waits for A"
    Then the answer is RRT_INVALID with RGS_WAITS_LOOP and nothing of his set is written
```

**Gaps:** None.

## Amendment 2026-12-27 — Architecture principles on the shared tier (RRT-AP-1 to RRT-AP-4) (ADR-151; Approved)

> **Status:** Approved by the user 2026-12-27. derivedFromHld: 0.99.37 (decision 139, ADR-151 note of 2026-12-27 on architecture principles). Types: SharedTypes.md ST-AP-1. Counterpart: RegisterService.md RGS-AP-1 to RGS-AP-12.

- **RRT-AP-1 Three more kinds.** `principle`, `principle_assessment` and `principle_exception` are planning records under RRT-TP-1 to RRT-TP-6. The parent of the last two is their principle and the subject their element.
- **RRT-AP-2 Checks.** RRT-TP-2 also runs RGS-AP-1, RGS-AP-2, RGS-AP-7 and the note rule of RGS-AP-5, by the same code. An agreed principle without `agreed_at` → `RRT_INVALID` with `RGS_CORE_FIELD_VALUE`. When the stored and the received principle are both agreed with the same `agreed_at` and the wording differs → `RRT_INVALID` with `RGS_PRINCIPLE_AGREED`. A later `agreed_at` is accepted: the member changed the wording in draft and agreed it again before publishing.
- **RRT-AP-3 What the server does not check.** It cannot tell a person from an agent, so RGS-AP-4 is the desktop's rule and the publish card is the person's check. It stores `made_at`, `made_by` and `agreed_at` as received, and does not ask RGS-AP-6.
- **RRT-AP-4 Report.** `report` takes `principle_check`, with the local tier's results and counts for the same date. `element_changed_at` is this tier's own time and may differ from a desktop's.

```sql
-- module register_runtime, migration 3 (PostgreSQL). The table is not rebuilt.
-- spec: ordin-desktop/cross-cutting/DatabaseMigrations#DM-RG-5
ALTER TABLE register_runtime.planning DROP CONSTRAINT planning_record_kind_check;
ALTER TABLE register_runtime.planning DROP CONSTRAINT planning_check;
ALTER TABLE register_runtime.planning ADD CONSTRAINT planning_record_kind_check CHECK (record_kind IN ('target','target_line','pattern',
  'pattern_role','pattern_following','pattern_exception','pattern_link','principle','principle_assessment','principle_exception'));
ALTER TABLE register_runtime.planning ADD CONSTRAINT planning_check CHECK ((record_kind IN ('target','pattern','principle')) = (parent_id IS NULL));
```

Adding a check reads every row once under a lock on the table. Rollback: the operator's database backup.

| Condition | Status | Code | Response Body |
|---|---|---|---|
| The wording of an agreed principle differs with the same `agreed_at` | 400 | `RRT_INVALID` | `{"code":"RRT_INVALID","items":[{"id":…,"reason":"RGS_PRINCIPLE_AGREED"}]}` |
| A second assessment for one principle and element | 400 | `RRT_INVALID` | same shape, reason `RGS_PLANNING_DUPLICATE` |
| Two members change one principle | 409 | `RRT_STALE_BASE` | `{"code":"RRT_STALE_BASE","conflicts":[…]}` |

```gherkin
Feature: Architecture principles on the shared tier (RRT-AP-1 to RRT-AP-4)
  Scenario: Happy path — two desktops, one check
    Given a principle with assessments and an exception published by one desktop
    When another desktop pulls
    Then principle_check gives the same results and counts on both desktops and the server for the same date
  Scenario: Edge case — agreed again before publishing
    Given a published agreed principle
    When a member sets it to draft, changes its statement, agrees it and publishes once
    Then the change is accepted
  Scenario: Error path — two assessments of one element
    Given Ana published an assessment of Billing
    When Ben publishes another for the same principle and element
    Then the answer is RRT_INVALID with RGS_PLANNING_DUPLICATE and nothing of his set is written
  Scenario: Migration 3 keeps everything
    Given a planning table with rows of each of the seven kinds
    When migration 3 runs
    Then every row is equal to before, a principle without a parent is accepted and an assessment without one is refused
```

- **Performance:** `principle_check` with 20 principles over 5,000 elements and 20,000 assessments under 2 s p95 on a local network.
- **Security:** as RRT-TP: membership and role first, every query by `team_id`, values bound as parameters.
- **Observability:** the present log fields, with `planning_items`; no record text.

**Gaps:** None.
