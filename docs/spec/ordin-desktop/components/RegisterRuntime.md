# SPEC: Register Runtime

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-22 (added 2026-12-22, ADR-151, decision 128); the amendment of 2026-12-23 (application fits, `portfolio` and `matrix` reports) was approved by the user 2026-12-24
> **Mode:** greenfield
> **derivedFromHld:** 0.99.23; the amendment of 2026-12-23: 0.99.25 (decision 129)
> **Crate:** `ordin-register-runtime` · **Build phase:** 7 · **Programs:** T · **Build switch:** `register-runtime`
> **Dependencies:** Team Server, Remote API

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
