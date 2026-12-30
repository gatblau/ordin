# SPEC: LeanIX Import

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-30 (ADR-154, decision 154)
> **Mode:** greenfield
> **derivedFromHld:** 0.99.46
> **Crate:** `ordin-leanix-import` (new) · **Build phase:** 6 · **Programs:** D · **Build switches:** `leanix` and `register`, both
> **Dependencies:** Shared types, LeanIX Adapter, Register Service

## Table of contents

Purpose · Approach · Shared Context · Public Interface · Internal Logic · Data Model · Error Table · Acceptance Criteria · Performance, Security, Observability · Gaps

## Purpose

LeanIX Import fills a workspace's architecture register from the LeanIX workspace the person is signed in to, and later brings in what changed there. It reads whole types of Fact Sheets in pages, turns them into rows of the register, and hands the rows to the Register Service, which works out a preview. It writes nothing itself, in LeanIX or in the register: the person reads the preview, and the Register Service writes what the person confirmed.

## Approach

A crate of its own above the LeanIX Adapter and the Register Service, so neither has to know the other. It has three parts: a reader, which asks for pages; a mapping, which is one function from replies to rows with no network, clock or database, so every rule of it is tested alone; and a hand-over to `Register::read_change_set` (RegisterService.md RGS-CI-2).

Every import reads everything of the chosen types. A trial against a real workspace on 2026-12-30 returned 500 applications with eight relations each in about 1 s and under 0.4 MiB, so a workspace of some thousand Fact Sheets takes some ten requests. Rejected: asking first for a list of change marks and then for the changed Fact Sheets only (it saves few requests, needs a second way of reading, and misses a change whenever a mark does not move); LeanIX's Integration API (it refuses an account without administrator rights, confirmed by the same trial); one request for each Fact Sheet (thousands of requests).

The crate owns the error prefix `LXI_`. `LEANIX_` and `RGS_` codes pass through unchanged.

## Shared Context

### LeanIX Adapter (LeanixAdapter.md LXA-BR-1 to LXA-BR-3; copied)

```rust
pub struct BulkRead { pub fs_type: GraphqlName, pub ids: Option<Vec<FactSheetId>> /* 1–500 */, pub fields: Vec<GraphqlName> /* 0–30 */,
    pub relations: Vec<BulkRelation> /* 0–12 */, pub lifecycle: bool, pub relation_dates: bool,
    pub first: u32 /* 1–500 */, pub after: Option<String> }
pub struct BulkRelation { pub name: GraphqlName, pub fields: Vec<GraphqlName> /* 0–5 */ }
pub struct BulkPage { pub items: Vec<BulkFactSheet>, pub total: u64, pub next: Option<String> }
pub struct BulkFactSheet { pub id: FactSheetId, pub name: String, pub fs_type: String,
    pub fields: serde_json::Map<String, serde_json::Value>, pub lifecycle: Option<Vec<BulkPhase>>,
    pub relations: std::collections::BTreeMap<String, BulkRelationList> }
pub struct BulkPhase { pub phase: PhaseName, pub start_date: Option<chrono::NaiveDate> }
pub struct BulkRelationList { pub total: u64, pub ends: Vec<BulkEnd> }
pub struct BulkEnd { pub relation_id: String, pub target: FactSheetId, pub fields: serde_json::Map<String, serde_json::Value>,
    pub active_from: Option<chrono::NaiveDate>, pub active_until: Option<chrono::NaiveDate> }
impl LeanixAdapter {
    pub async fn workspace(&self) -> Result<Option<LeanixWorkspace>, LeanixError>;   // { host, workspace }
    pub async fn data_model(&self) -> Result<serde_json::Value, LeanixError>;
    pub async fn bulk_page(&self, req: &BulkRead) -> Result<BulkPage, LeanixError>;
    pub async fn bulk_relation(&self, id: &FactSheetId, fs_type: &GraphqlName, relation: &BulkRelation, relation_dates: bool, first: u32)
        -> Result<BulkRelationList, LeanixError>;
}
```

### Register Service (RegisterService.md RGS-CI-1 to RGS-CI-8; copied)

```rust
pub struct ConnectorBatch { pub connector: ConnectorName, pub scope: String, pub rows: Vec<ConnectorRow>, pub covers: Covers }
pub struct ConnectorRow { pub external_id: String, pub item: ConnectorItem }
pub enum ConnectorItem {
    Element { core_type: CoreType, supplied: Map<String, Value>, parent: Supplied<String> /* the parent's external id */ },
    Relation { kind: RelationKind, from: String, to: String /* external ids */, supplied: Map<String, Value> } }
pub enum Supplied<T> { No, Empty, Is(T) }
pub struct Covers { pub elements: Vec<CoreType>, pub relations: Vec<(RelationKind, CoreType, CoreType)> }
impl RegisterService { pub async fn at(&self, at: RegisterAt, need: Need) -> Result<Register, RegisterError>; }
impl Register {
    pub async fn linked_elements(&self, connector: &ConnectorName, scope: &str) -> Result<Vec<(CoreType, String)>, RegisterError>;
    pub async fn read_change_set(&self, batch: ConnectorBatch) -> Result<ConnectorPreview, RegisterError>;
}
```

`ConnectorName` is `leanix`. The scope is `<host>/<workspace>`, for example `xx-1.leanix.net/AcmeWs`.

### Constants (no environment variable is read by this crate)

| Constant | Value |
|---|---|
| `PAGE` | 500 Fact Sheets, halved on `LEANIX_TOO_LARGE`, never below 25 |
| `SPACING` | 200 ms between the starts of two requests, so at most 300 a minute |
| `ROWS_MAX` | 100,000 rows in one import |
| `READ_LIMIT` | 10 minutes for one read |
| `DEFAULT_TYPES` | application, business_capability, it_component, interface |

## Public Interface

```rust
pub struct LeanixImport { /* private */ }
impl LeanixImport {
    pub fn new(adapter: Arc<LeanixAdapter>, register: Arc<RegisterService>) -> LeanixImport;
    /// `register.leanix_choices`. No network call.
    pub async fn choices(&self, at: RegisterAt) -> Result<LeanixChoices, LeanixImportError>;
    /// `register.leanix_read`. Writes nothing in the register's items.
    pub async fn read(&self, at: RegisterAt, types: Vec<CoreType>) -> Result<LeanixPreview, LeanixImportError>;
    /// `register.leanix_progress`. `None` when nothing is being read.
    pub fn progress(&self) -> Option<LeanixProgress>;
    /// `register.leanix_stop`. Does nothing when nothing is being read.
    pub fn stop(&self);
}
#[serde(rename_all = "snake_case")] pub struct LeanixChoices { pub workspace: Option<String>, pub needs_sign_in: bool, pub types: Vec<TypeChoice> }
#[serde(rename_all = "snake_case")] pub struct TypeChoice { pub core_type: CoreType, pub chosen: bool }
#[serde(rename_all = "snake_case")] pub struct LeanixProgress { pub core_type: CoreType, pub read: u32, pub total: u32 }
#[serde(rename_all = "snake_case")] pub struct LeanixPreview { pub preview: ConnectorPreview, pub not_brought: Vec<NotBrought> /* ≤ 100 */ }
#[serde(rename_all = "snake_case")] pub struct NotBrought { pub why: NotBroughtWhy, pub name: String /* 1–64 */, pub count: u32 }
#[serde(rename_all = "snake_case")] pub enum NotBroughtWhy { TypeNotInLeanix, TypeHasNoPlace, RelationHasNoPlace, ParentHasNoPlace, OtherEndNotHere, ValueUnknown, Shortened }

#[derive(Debug, thiserror::Error)] #[error("{code}")]
pub struct LeanixImportError { pub code: &'static str, pub detail: Option<String>, pub retryable: bool }
```

| Public item | Called by |
|---|---|
| `new` | the desktop program (OrdinDesktop.md DSK-CI-1) |
| `choices`, `read`, `progress`, `stop` | the program's Service API (ServiceApi.md SVC-CI-1) |

The import is written by `Register::apply_change_set`, called by the Service API with the `import_id` of the preview.

### Example

One application of a page:

```json
{"id":"6a1f0000-0000-4000-8000-0000000000c3","name":"Billing","type":"Application","description":"Sends invoices.","businessCriticality":"missionCritical",
 "lifecycle":{"phases":[{"phase":"active","startDate":"2024-06-01"}]},
 "relApplicationToITComponent":{"totalCount":1,"edges":[{"node":{"id":"7b2e0000-0000-4000-8000-000000000001","factSheet":{"id":"0b2e0000-0000-4000-8000-000000000091"}}}]}}
```

gives two rows:

```json
[{"external_id":"6a1f0000-0000-4000-8000-0000000000c3","item":{"element":{"core_type":"application","supplied":{"name":"Billing","description":"Sends invoices.","criticality":"mission_critical","lifecycle":[{"phase":"active","start":"2024-06-01"}]},"parent":"no"}}},
 {"external_id":"7b2e0000-0000-4000-8000-000000000001","item":{"relation":{"kind":"uses","from":"6a1f0000-0000-4000-8000-0000000000c3","to":"0b2e0000-0000-4000-8000-000000000091","supplied":{}}}}]
```

## Internal Logic

- **LXI-1 The choices.** The eleven types of LXI-4, in that order. `chosen` is true for the types of which the register already has linked elements of this scope; when it has none, for `DEFAULT_TYPES`. With LeanIX not connected, `workspace` is `None` and the types are given all the same.
- **LXI-2 Before reading.**
  1. An empty list of types → `LXI_NOTHING_CHOSEN`. A read already under way → `LXI_BUSY`.
  2. `register.at(at, Need::Change)`; its refusal passes through. `adapter.workspace()` is `None` → `LEANIX_NOT_CONNECTED`.
  3. `adapter.data_model()`. `data.factSheets` and `data.relations` must be objects, else `LEANIX_RESPONSE_INVALID`. A chosen type that is not in `factSheets` is counted as `TypeNotInLeanix` and not read; when none is left → `LXI_NOTHING_CHOSEN`.
- **LXI-3 Reading.** One request at a time, `SPACING` apart, type by type in the order of LXI-4.
  1. The fields asked for are `description`, and those of LXI-5 that the data model lists for the type. `lifecycle` is asked for when the data model lists it. The relations are those of LXI-6 for the type that are in the data model's `relations` as an end whose `name` is the relation's and whose `factSheetType` is the type or `*`; `description` of a relation is asked for when its `fields` list it.
  2. Pages follow `next` until it is `None`. `LEANIX_TOO_LARGE` → the same page is asked for at half the size, and the smaller size is kept for the rest of the type; at 25 the code is returned.
  3. The first page with relations is asked for with `relation_dates`. When LeanIX answers `LEANIX_GRAPHQL_ERROR`, the page is asked for once more without them, and the rest of the import does not ask for them. A second refusal is returned.
  4. A relation list whose `total` is above the number of its ends is read whole with `bulk_relation(first: total)`. Still fewer → `LEANIX_RESPONSE_INVALID`.
  5. A Fact Sheet met twice is taken once, as read last.
  6. The rows pass `ROWS_MAX` → `LXI_TOO_LARGE`. `READ_LIMIT` has passed → `LXI_TIMED_OUT`. `stop` was called → `LXI_STOPPED`. Each of the three, and every adapter error, ends the read; the pages read are dropped and no preview is made.
  7. Waiting after "too many requests", a new try after a failed connection and a pass that runs out are the adapter's (LeanixAdapter.md §1 and §5).
- **LXI-4 Types.** Application → `application`; BusinessCapability → `business_capability`; ITComponent → `it_component`; Interface → `interface`; DataObject → `data_object`; Organization → `organisation`; Provider → `provider`; TechnicalStack → `technical_stack`; Platform → `platform`; Initiative → `initiative`; Objective → `objective`. Of every other type of the data model, at most 40, one page of size 1 without fields is asked for; its `total`, when above 0, is counted as `TypeHasNoPlace` under the type's name. A refusal of that page leaves the type out of the count and does not end the read.
- **LXI-5 Fields.** A field is **supplied** when LeanIX was asked for it and its value has a place here. A supplied field may be empty.

  | LeanIX | Register field | Value |
  |---|---|---|
  | `name` | `name` | trimmed; over 200 characters cut at 200 and counted as `Shortened` |
  | `description` | `description` | absent → empty; over 20,000 characters cut and counted as `Shortened` |
  | `lifecycle` | `lifecycle` | `plan`, `phaseIn`, `active`, `phaseOut`, `endOfLife` → `plan`, `phase_in`, `active`, `phase_out`, `end_of_life`; a phase without a date is left out |
  | `businessCriticality` | `criticality` | `missionCritical` → `mission_critical`, `businessCritical` → `high`, `businessOperational` → `medium`, `administrativeService` → `low`; absent → empty |
  | `technicalSuitability` (applications only) | `technical_fit` | `inappropriate` → `poor`, `unreasonable` → `insufficient`, `adequate` → `adequate`, `fullyAppropriate` → `excellent`; absent → empty |

  A value that is in neither row's list is not supplied, so what the register has stays, and is counted as `ValueUnknown` under the name of the LeanIX field. Radar, maturity, business fit, tags, notes and extra fields are never supplied.
- **LXI-6 Relations.** Each is read from one side only, with the row's external id = the relation's id.

  | Read on | LeanIX relation | Row |
  |---|---|---|
  | BusinessCapability, Organization | `relToParent` | the element's `parent`: the other end, or `Empty` when there is none |
  | every other type | `relToParent` | none; counted as `ParentHasNoPlace` under the type's name |
  | Application | `relApplicationToBusinessCapability` | `supports`, this → other |
  | Application | `relApplicationToITComponent` | `uses`, this → other |
  | Application | `relApplicationToDataObject` | `accesses`, this → other |
  | Application | `relProviderApplicationToInterface` | `provided_by`, other → this |
  | Application | `relConsumerApplicationToInterface` | `consumed_by`, other → this |
  | Application, ITComponent | `relToRequires` | `depends_on`, this → other |
  | Application, ITComponent | `relToSuccessor` | `replaces`, other → this |
  | Interface | `relInterfaceToDataObject` | `carries`, this → other |
  | ITComponent | `relITComponentToProvider` | `provides`, other → this |
  | ITComponent | `relITComponentToTechnologyStack` | `groups`, other → this |

  Every other relation the data model has between two types that are read is not read; it is named once as `RelationHasNoPlace` with `count` 0, which means *not counted*.

  `supplied` holds `description` when it was asked for, cut at 2,000 characters, and `valid_from` and `valid_to` from `active_from` and `active_until` when the dates were asked for.
- **LXI-7 What is gone.** Before the hand-over, the linked elements (`linked_elements`) of the types that were read and that no page held are asked for by id, 500 at a time, with the same fields.
  1. A Fact Sheet that comes back is added to the rows: it moved between two pages while they were read.
  2. When an answer holds an id that was not asked for, or a page of this step is refused, `covers` is left empty: nothing is reported as gone, and the import goes on.
  3. Otherwise `covers` names the types that were read and the catalogue rows of the relations that were read on them.
- **LXI-8 The hand-over.** `read_change_set(batch)`; its preview is returned with `not_brought`, equal reasons and names added up. The other end of a relation that is in no row and in no linked element is reported by the Register Service (RGS-CI-5) and is counted here as `OtherEndNotHere` under the relation's LeanIX name.
- **LXI-9 Nothing is sent to LeanIX but reads.** The crate calls no method of the adapter other than the four of *Shared Context* and `needs_sign_in`.

## Data Model

None. The preview is kept by the Register Service for 30 minutes (RGS-CI-2). Nothing read from LeanIX is written to a file or a log.

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| No type chosen, or none of the chosen types is in this LeanIX workspace | 400 | `LXI_NOTHING_CHOSEN` | `{"code":"LXI_NOTHING_CHOSEN","message":"…"}` |
| Another read is under way | 409, retryable | `LXI_BUSY` | same shape |
| More than 100,000 rows | 413 | `LXI_TOO_LARGE` | same shape |
| 10 minutes have passed | 504, retryable | `LXI_TIMED_OUT` | same shape |
| The person stopped the read | 409 | `LXI_STOPPED` | same shape |
| LeanIX is not connected, the sign-in has ended, LeanIX is busy, unreachable or answers in a form that cannot be read | as LeanixAdapter.md | the `LEANIX_` code | same shape |
| The register refuses | as RegisterService.md | the `RGS_` code | same shape |

## Acceptance Criteria

Every scenario uses a LeanIX stand-in (`wiremock`); none contacts LeanIX.

```gherkin
Feature: LeanIX Import (LXI-1 to LXI-9)

  Scenario: Happy path — a workspace is read in pages
    Given a LeanIX with 1,000 applications and no other chosen type
    When they are read into an empty register
    Then one request for the data model and two for pages were sent, and none for a single Fact Sheet
    And the preview has 1,000 added

  Scenario: Happy path — every row of the mapping
    Given one Fact Sheet of each of the eleven types, and one relation of each row of LXI-6
    Then the rows have the types, kinds and directions of the two tables

  Scenario: Happy path — nothing but reads
    When an import runs from the choices to the end
    Then no request holds the word "mutation" and none goes to the Integration API

  Scenario: Happy path — what has no place is counted
    Given a LeanIX with 12 Fact Sheets of the type Contract
    Then not_brought has TypeHasNoPlace, Contract, 12, and no Contract is in the rows

  Scenario: Edge case — a relation that has no place
    Given a data model with relApplicationToPlatform, which LXI-6 does not have
    Then not_brought names it once as RelationHasNoPlace with count 0, and it is not asked for

  Scenario: Edge case — a page that is too large
    Given a page of 500 that is over the adapter's limit
    Then the same page is asked for with 250, and the read ends with every Fact Sheet once

  Scenario: Edge case — a long relation list
    Given an application whose list says totalCount 120 and holds 100
    Then the list is asked for once with first 120, and 120 relations are in the rows

  Scenario: Edge case — relation dates are not known to this LeanIX
    Given a LeanIX that refuses a query with activeFrom
    Then the page is asked for once more without the dates, and later pages do not ask for them

  Scenario: Edge case — a Fact Sheet moves between pages
    Given a linked application that no page holds and that LeanIX returns when asked by id
    Then it is not reported as gone

  Scenario: Edge case — the question by id is answered with something else
    Given an answer that holds an id nobody asked for
    Then nothing is reported as gone and the import can go on

  Scenario: Edge case — a value LeanIX was given by its owners
    Given an application with businessCriticality "platinum"
    Then criticality is not supplied, and not_brought counts one ValueUnknown under businessCriticality

  Scenario: Edge case — the pace
    When 20 pages are read from a stand-in that answers at once
    Then two requests never start less than 200 ms apart

  Scenario: Error path — LeanIX asks to wait
    Given a 429 with Retry-After 5
    Then the next request is sent no sooner than 5 s later

  Scenario: Error path — the sign-in ends while reading
    Given a pass that LeanIX refuses, and a renewal that it refuses
    Then LEANIX_SIGN_IN_NEEDED is returned and there is no preview

  Scenario: Error path — stopped
    When stop is called after the third page
    Then LXI_STOPPED is returned, progress is none, and the register is as it was

  Scenario: Error path — a second read
    Given a read under way
    When another is started
    Then LXI_BUSY is returned and the first goes on

  Scenario: Error path — no type chosen
    Then LXI_NOTHING_CHOSEN is returned and nothing was sent
```

## Performance / Security / Observability

- **Performance:** on the test server, network left out, mapping 5,000 Fact Sheets with 20,000 relations takes under 2 s, and `read` with the Register Service's preview under 10 s. At most one request is under way at any time.
- **Security:** the person's own sign-in only; no token, no administrator, no set-up in LeanIX. The pass never leaves the adapter. Text from LeanIX is stored as data and is never placed in an instruction to a model. Ids and cursors from LeanIX travel as GraphQL variables; names spliced into a query pass `GRAPHQL_NAME`. No agent tool reaches this crate.
- **Observability:** `leanix_import.read { requests, rows, not_brought, duration_ms }` and `leanix_import.failed { code }`. No name, id, value, type or relation name of the workspace is logged.

## Gaps

None. Shapes that no recorded answer proves are assumptions SA-CI-03 to SA-CI-06 (phase-1-analysis.md); each has a stated way out that loses no data.
