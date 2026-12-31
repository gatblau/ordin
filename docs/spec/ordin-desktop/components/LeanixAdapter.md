# SPEC: LeanIX Adapter

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-19 (added 2026-12-18, ADR-148, decision 124; rewritten 2026-12-18 for ADR-149, decision 125: sign-in window, check-only runs). **Amended 2026-12-21 (ADR-150, decision 127; Approved by the user 2026-12-21):** the pass is renewed by a request Ordin sends itself with the renewal pass, not by reloading the page; this changes Purpose, Approach, the Constants table, `SignInWindow`, Internal Logic §1, §3, §4, §5 and §8, the Data Model, the Error Table, the Gherkin, Performance / Security / Observability and Gaps. Every other section stands as Approved. **Amended 2026-12-22 (plan 45 FU-008 catch-up; Approved by the user 2026-12-22):** the Public Interface gains `needs_sign_in`, the method LeanixService.md §8 `status` calls; the Called by table names it.
> **Mode:** greenfield
> **derivedFromHld:** 0.99.21
> **Crate:** `ordin-leanix` · **Build phase:** 2 · **Programs:** D · **Build switch:** `leanix`
> **Dependencies:** Identity and Credentials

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

The LeanIX Adapter is ordin's typed client for one LeanIX workspace (ADR-148), reached with the pass of the person's own sign-in in the LeanIX sign-in window (ADR-149). It checks the LeanIX page address the person gives, opens the sign-in window through an interface the desktop program implements, takes the LeanIX pass and the **renewal pass** the loaded page keeps (ADR-150), and holds both in memory as secrets. Five minutes before the pass ends it sends LeanIX the page's own renewal request with the renewal pass, takes the new pass and the new renewal pass, and writes both back into the window's page storage so a restart of Ordin can read them again without a sign-in; when LeanIX refuses the renewal it marks LeanIX as needing sign-in and never shows the window by itself. It reads the workspace's data model, reads one Fact Sheet and pages through Fact Sheets of a type, sends a Fact Sheet change as a check-only run, and creates or updates a Fact Sheet with a list of patches. It also lists report bookmarks, reads one bookmark, and creates a bookmark from a body the caller supplies. It hands the address, never a secret, to Identity to keep; the only other place a pass is kept is the sign-in window's own page storage (ADR-150 decision 2). It owns nothing but the calls: it keeps no tables, offers no tools and asks no approval. The LeanIX Service owns those (LeanixService.md). A write is sent at most once. When its outcome cannot be known, the adapter says so and never sends it again.

## Approach

A typed HTTPS client over the LeanIX API on the workspace's **shared regional host** (`<region>-<n>.leanix.net`; SA-LX-1). Fact Sheets go through GraphQL (`POST /services/pathfinder/v1/graphql`); bookmarks and the data model through REST under `/services/pathfinder/v1/`. Every request carries `Authorization: Bearer <pass>`. The passes come from a `SignInWindow`, an interface this crate owns and the desktop program implements with a system web-view window (ADR-100; OrdinDesktop.md DSK-LX-2), so the adapter is tested with a fake window and wiremock and never depends on a web view. The window is used to sign in, to read the stored passes after a restart and to write the renewed passes back; every renewal itself is a request the adapter sends (Internal Logic §5), and the request's shape lives in one function, so a change by LeanIX is a change in one place (R-143). Every GraphQL document is a constant compiled into the crate, with GraphQL names spliced in only after they pass the `GRAPHQL_NAME` pattern. No caller text becomes a GraphQL document. Values always travel as GraphQL variables. Check-only documents and apply documents are separate constants: only the check-only documents carry `validateOnly: true`, so an apply request can never be sent as a check and a check can never be read as applied. Patch values are JSON text, built only through `Patch` constructors. Bookmark bodies and the data model stay `serde_json::Value`: their shape is not documented, and ordin never synthesises it (SA-LX-5). Rejected: a free-form GraphQL tool (an agent could send any mutation without the typed approval text); types generated from the workspace's API description (it needs a live workspace at build time); an MCP LeanIX server through the Connection Binder (outside the approval path, as ADR-106 found for Jira); renewing the pass on a timer whether or not LeanIX is used (it sends requests for nothing while the person is away); renewing by a hidden reload of the page (disproved by the spike of 2026-12-19 to 2026-12-21, SA-LX-10: the page reuses its stored pass while unexpired and did not renew after expiry on a reload); removing the stored passes to force the page to renew (it signs the window out); keeping the renewal pass in memory only (the person would sign in at every restart of Ordin); changing the window's user agent (ADR-150 rejects it as a way to quiet the organisation's new-device email).

The adapter owns the error prefix `LEANIX_`.

## Shared Context

### Identity (IdentityAndCredentials.md ID-LX-1, ID-LX-5 to ID-LX-8; copied)

```rust
// crate ordin-identity (owner)
pub enum CredentialKind { /* … */ Jira, /* added ADR-148: */ Leanix }
pub struct LeanixAccess {
    pub credential_id: CredentialId,
    pub host: String,       // e.g. "xx-1.leanix.net"
    pub workspace: String,  // e.g. "AcmeWs"
}
impl IdentityService {
    /// The person's single active LeanIX credential; Ok(None) when there is none.
    /// A credential marked as needing sign-in → CRED_SIGN_IN_REQUIRED.
    pub async fn leanix_access(&self) -> Result<Option<LeanixAccess>, CredError>;
    /// Keeps an address this adapter has signed in to and checked (Internal Logic §3).
    /// The same address again updates the row in place and clears its needing-sign-in mark.
    pub async fn save_leanix_address(&self, host: &str, workspace: &str) -> Result<Credential, CredError>;
    /// The kept address whether or not it is marked as needing sign-in; Ok(None) when there is none.
    pub async fn leanix_address(&self) -> Result<Option<LeanixAccess>, CredError>;
    /// Marks the credential as needing sign-in; leanix_access answers CRED_SIGN_IN_REQUIRED from then on.
    pub async fn report_refused(&self, credential_id: CredentialId, reason_code: &str) -> Result<(), CredError>;
}
// CredError::code() -> &'static str; CredError::retryable() -> bool
```

### Identifiers

```rust
/// A LeanIX Fact Sheet identifier: a UUID in its hyphenated lower-case text form.
pub struct FactSheetId(pub String);   // ^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$
/// A bookmark identifier: the same UUID text form.
pub struct BookmarkId(pub String);    // same pattern
/// A GraphQL name: a Fact Sheet type, field or relation name.
pub struct GraphqlName(pub String);   // GRAPHQL_NAME = ^[_A-Za-z][_0-9A-Za-z]{0,63}$
```

### Constants (chosen here; no environment variable is read by this crate)

| Constant | Value |
|---|---|
| `LEANIX_HOST` pattern | `^[a-z0-9][a-z0-9-]{0,62}\.leanix\.net$` (SA-LX-1) |
| `WORKSPACE_NAME` pattern | `^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$` (SA-LX-9) |
| `ADDRESS_BYTES` | 1–2,048 bytes after trimming |
| `PASS_BYTES` | 1–16,384 bytes, for the pass and for the renewal pass |
| `RENEWAL_PATH` | `/services/mtm/v1/oauth2/token` on the checked address's host (SA-LX-12) |
| `RENEWAL_CONTENT_TYPE` | `application/x-www-form-urlencoded` |
| `RENEWAL_FIELDS` | the form field names `refresh_token`, `client_id`, `grant_type`, `workspace` (SA-LX-12); `refresh_token` is the renewal pass; `client_id` is the constant `local`; `grant_type` is the constant `refresh_token`; `workspace` is the workspace name of the checked address (SA-LX-12, verified by §7.22 step 2a on 2026-12-21) |
| `SIGN_IN_TIMEOUT` | 10 minutes for the person to sign in in the shown window |
| `RENEW_TIMEOUT` | 30 s: the longest the renewal request waits for LeanIX's answer, the longest `read_stored` waits for the stored passes, and the longest `store_passes` is awaited |
| `RENEW_MARGIN` | 300 s: a pass whose `exp` is within it is renewed before the call (SA-LX-2) |
| `REQUEST_TIMEOUT` | 30 s per attempt; connect timeout 10 s |
| `MAX_RESPONSE_BYTES` | 8 MiB, counted while reading the body |
| `READ_ATTEMPTS` | 3 (first attempt plus two retries) |
| `BACKOFF` | 1 s, then 2 s, each ±20 % uniform jitter |
| `RETRY_AFTER_CAP` | 30 s; a `Retry-After` above it is not waited for |
| `PAGE_SIZE` | 1–100 Fact Sheets per page, default 50 |
| `MAX_PATCHES` | 50 per write |
| `MAX_PATCH_VALUE_BYTES` | 16 KiB of JSON text per patch |
| `MAX_FIELDS` | 30 field names and 10 relation names per Fact Sheet read |
| `USER_AGENT` | `ordin/<version>` (the program's shared client) |

TLS is rustls through the workspace's `reqwest` (`default-features = false, features = ["json", "rustls"]`). Only `https` is used. Addresses are parsed with the workspace's `url` crate. The API base address can be overridden only by the `test-support` feature, for `wiremock`.

## Public Interface

```rust
pub struct LeanixAdapter { /* private: identity, window, http client, pass and renewal-pass cache */ }

pub struct LeanixAdapterDeps {
    pub identity: std::sync::Arc<ordin_identity::IdentityService>,
    /// The program's implementation of the LeanIX sign-in window (OrdinDesktop.md DSK-LX-2).
    pub window: std::sync::Arc<dyn SignInWindow>,
    /// The program's shared client (User-Agent ordin/<version>).
    pub http: reqwest::Client,
}

/// The LeanIX sign-in window. Owned by this crate, implemented by the desktop program (ADR-100).
/// How an implementation reads and writes the page's passes is fixed in OrdinDesktop.md DSK-LX-2 (SA-LX-10).
#[async_trait::async_trait]
pub trait SignInWindow: Send + Sync + 'static {
    /// Shows the window at `page_url` and waits until the loaded LeanIX page holds a pass and a renewal pass,
    /// the person closes the window, or `timeout` passes. Closes the window before answering.
    async fn sign_in(&self, page_url: &url::Url, timeout: std::time::Duration) -> Result<CapturedPasses, WindowError>;
    /// Loads `page_url` in the same window, never shown to the person, reads the two passes the page
    /// has stored and waits for them for at most `timeout`. It must not show any window, whatever the page does.
    /// Used only when the adapter holds no passes (after a restart of Ordin).
    async fn read_stored(&self, page_url: &url::Url, timeout: std::time::Duration) -> Result<CapturedPasses, WindowError>;
    /// Writes both passes into the window's page storage under the two keys the LeanIX page uses
    /// (OrdinDesktop.md DSK-LX-2), without showing the window. Called after every renewal.
    async fn store_passes(&self, page_url: &url::Url, passes: &CapturedPasses) -> Result<(), WindowError>;
    /// Removes the window's browser storage (cookies, local storage, cache). Called on Disconnect.
    async fn clear_storage(&self) -> Result<(), WindowError>;
}
/// The pass (without the "Bearer " prefix) and the renewal pass the page keeps. Debug prints "[redacted]" for both.
pub struct CapturedPasses {
    pub pass: secrecy::SecretString,
    pub renewal_pass: secrecy::SecretString,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowError {
    /// The person closed the shown window before a pass was read.
    ClosedByPerson,
    /// The passes were not read or written within the timeout.
    TimedOut,
    /// The window could not be made or loaded (no web view, page failed to load), or the page held no stored passes.
    Unavailable,
}

/// A checked LeanIX address.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LeanixAddress {
    pub host: String,       // matches LEANIX_HOST, lower-case
    pub workspace: String,  // matches WORKSPACE_NAME, case kept
}
impl LeanixAddress {
    /// Internal Logic §2. No network call.
    pub fn parse(page_address: &str) -> Result<LeanixAddress, LeanixError>;
    /// "https://{host}/{workspace}/" — the page the window shows and loads (SA-LX-9).
    pub fn page_url(&self) -> url::Url;
    /// "https://{host}/services/pathfinder/v1/" — the API base.
    pub fn api_base(&self) -> url::Url;
    /// "https://{host}/services/mtm/v1/oauth2/token" — the renewal request's address (SA-LX-12).
    pub fn renewal_url(&self) -> url::Url;
}

impl LeanixAdapter {
    pub fn new(deps: LeanixAdapterDeps) -> Self;

    /// Checks the address, opens the sign-in window, checks the pass with one read and keeps
    /// the address through Identity (Internal Logic §3). The pass is never logged, echoed or returned.
    pub async fn connect(&self, page_address: &str) -> Result<LeanixWorkspace, LeanixError>;
    /// Opens the sign-in window for the kept address (Internal Logic §4).
    pub async fn sign_in_again(&self) -> Result<LeanixWorkspace, LeanixError>;
    /// The connected workspace from `identity.leanix_address()`, or Ok(None) when no credential exists.
    /// No network call and no window.
    pub async fn workspace(&self) -> Result<Option<LeanixWorkspace>, LeanixError>;
    /// Whether the kept LeanIX credential is marked as needing sign-in, or the last renewal was refused.
    /// No network call and no window. Calls `identity.leanix_access()`: `Ok(Some(access))` → true when
    /// `renewal_failed_for` equals `access.credential_id`, else false; `Ok(None)` → false; a `CredError`
    /// whose code is `CRED_SIGN_IN_REQUIRED` → true; any other `CredError` → `LEANIX_UNAVAILABLE` when
    /// retryable, else `LEANIX_SIGN_IN_NEEDED` (the mapping of §3 step 1).
    pub async fn needs_sign_in(&self) -> Result<bool, LeanixError>;
    /// Drops both passes and removes the window's browser storage (after the person disconnects).
    pub async fn forget_session(&self) -> Result<(), LeanixError>;

    pub async fn data_model(&self) -> Result<serde_json::Value, LeanixError>;
    pub async fn fact_sheet(&self, req: &FactSheetRead) -> Result<FactSheet, LeanixError>;
    pub async fn fact_sheets(&self, req: &FactSheetList) -> Result<FactSheetPage, LeanixError>;

    /// Check-only runs (Internal Logic §6.6): LeanIX checks the change and saves nothing.
    pub async fn check_create_fact_sheet(&self, fs_type: &GraphqlName, name: &str, patches: &[Patch])
        -> Result<CheckedChange, LeanixError>;
    pub async fn check_update_fact_sheet(&self, id: &FactSheetId, rev: Option<i64>, patches: &[Patch])
        -> Result<CheckedChange, LeanixError>;

    /// Applying writes, sent without the check-only flag.
    pub async fn create_fact_sheet(&self, fs_type: &GraphqlName, name: &str, patches: &[Patch])
        -> Result<FactSheetRef, WriteError>;
    pub async fn update_fact_sheet(&self, id: &FactSheetId, rev: Option<i64>, patches: &[Patch])
        -> Result<FactSheetRef, WriteError>;

    pub async fn bookmarks(&self, kind: Option<BookmarkType>) -> Result<Vec<BookmarkSummary>, LeanixError>;
    pub async fn bookmark(&self, id: &BookmarkId) -> Result<serde_json::Map<String, serde_json::Value>, LeanixError>;
    /// Sends the body as given; the caller removed `id` and set the name (LeanixService.md §6).
    pub async fn create_bookmark(&self, body: &serde_json::Map<String, serde_json::Value>)
        -> Result<serde_json::Map<String, serde_json::Value>, WriteError>;
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct LeanixWorkspace { pub host: String, pub workspace: String }

/// What a check-only run answered. Never a sign that anything was saved.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CheckedChange { pub next_rev: Option<i64> }

pub struct FactSheetRead {
    pub id: FactSheetId,
    /// When Some, `fields`, `relations` and `lifecycle` are read inside `... on <type>`.
    pub fs_type: Option<GraphqlName>,
    pub fields: Vec<GraphqlName>,       // 0–30
    pub relations: Vec<GraphqlName>,    // 0–10
    pub lifecycle: bool,
}
pub struct FactSheetList {
    pub fs_type: GraphqlName,
    /// Full-text search, 1–200 chars after trimming; None = all of the type.
    pub text: Option<String>,
    pub first: u32,                     // 1–100
    pub after: Option<String>,          // opaque cursor from the last page, 1–1,024 chars
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FactSheet {
    pub id: FactSheetId, pub name: String, pub fs_type: String, pub rev: i64,
    /// The requested fields as LeanIX returned them.
    pub fields: serde_json::Map<String, serde_json::Value>,
    /// Relation name → related Fact Sheets.
    pub relations: std::collections::BTreeMap<String, Vec<FactSheetRef>>,
    pub lifecycle: Option<Lifecycle>,
}
#[derive(Debug, Clone, serde::Serialize)]
pub struct FactSheetRef { pub id: FactSheetId, pub name: String, pub fs_type: String, pub rev: Option<i64> }
#[derive(Debug, Clone, serde::Serialize)]
pub struct FactSheetPage { pub items: Vec<FactSheetRef>, pub total: u64, pub next: Option<String> }

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Lifecycle { pub phases: Vec<LifecyclePhase> }
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecyclePhase { pub phase: PhaseName, pub start_date: chrono::NaiveDate }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PhaseName { Plan, PhaseIn, Active, PhaseOut, EndOfLife }

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BookmarkType { Inventory, Reporting, Visualizer, Dashboard, InventoryExport }
#[derive(Debug, Clone, serde::Serialize)]
pub struct BookmarkSummary { pub id: BookmarkId, pub name: String, pub kind: String }

#[derive(Debug, Clone, serde::Serialize)]
pub struct Patch {
    pub op: PatchOp, pub path: String,
    /// Absent for `remove` (SA-LX-3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}
#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PatchOp { Add, Replace, Remove }
impl Patch {
    /// `value` serialised to JSON text. Path per PATCH_PATH; value ≤ 16 KiB.
    pub fn replace_json(path: &str, value: &serde_json::Value) -> Result<Patch, LeanixError>;
    /// `{"op":"remove","path":…}`, with no `value` (SA-LX-3).
    pub fn remove(path: &str) -> Result<Patch, LeanixError>;
    /// `{"op":"add","path":"/<relation>/new_<n>","value":"{\"factSheetId\":\"<id>\"}"}`, n ≥ 1.
    pub fn add_relation(relation: &GraphqlName, n: u32, target: &FactSheetId) -> Patch;
    /// `{"op":"replace","path":"/lifecycle","value":"{\"phases\":[…]}"}`; the whole list.
    pub fn replace_lifecycle(l: &Lifecycle) -> Result<Patch, LeanixError>;
}
// PATCH_PATH = ^/[A-Za-z][A-Za-z0-9_]{0,63}(/[A-Za-z0-9_]{1,64}){0,3}$

#[derive(Debug, thiserror::Error)]
#[error("{code}")]
pub struct LeanixError {
    pub code: &'static str,
    /// LeanIX's own message for LEANIX_GRAPHQL_ERROR and LEANIX_NOT_FOUND from GraphQL, ≤ 300 chars; None otherwise.
    pub detail: Option<String>,
    pub retryable: bool,
}
#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// LeanIX answered and applied nothing.
    #[error("{0}")] Refused(LeanixError),
    /// Nothing left this computer; the person may try again.
    #[error("{0}")] NotSent(LeanixError),
    /// The request may have been applied; never resent.
    #[error("LEANIX_UNKNOWN_OUTCOME")] UnknownOutcome,
}
```

The two reads of whole types, `bulk_page` and `bulk_relation`, are in *Internal Logic* §9 (LXA-BR, ADR-154).

**Called by** (each interaction is listed on the caller's side too):

| Public item | Called by |
|---|---|
| `new` | the desktop program (OrdinDesktop.md DSK-LX-1, DSK-LX-2) |
| `SignInWindow` | implemented by the desktop program (DSK-LX-2); called only by this adapter |
| `LeanixAddress::parse` | this adapter; the LeanIX Service, to refuse a bad address before `connect` |
| `connect`, `sign_in_again`, `workspace`, `needs_sign_in`, `forget_session` | LeanIX Service, for `leanix.connect`, `leanix.sign_in_again`, `leanix.status` (`workspace` and `needs_sign_in`), `leanix.disconnect` |
| `data_model`, `fact_sheet`, `fact_sheets`, `bookmarks`, `bookmark` | LeanIX Service, read tools and the approval text |
| `check_create_fact_sheet`, `check_update_fact_sheet` | LeanIX Service, before an approval card is asked |
| `create_fact_sheet`, `update_fact_sheet`, `create_bookmark` | LeanIX Service, after an approval |
| `workspace`, `needs_sign_in`, `data_model`, `bulk_page`, `bulk_relation` | LeanIX Import (LeanixImport.md; *added 2026-12-30, ADR-154*) |
| `Patch::*` | LeanIX Service, when it turns a tool's changes into patches |

### Example

`fact_sheet(&FactSheetRead { id: "6a1f…-c3", fs_type: Some("BusinessCapability"), fields: ["description"], relations: ["relToParent"], lifecycle: true })` sends:

```json
{"query":"query FactSheet($id: ID!) { factSheet(id: $id) { id name type rev ... on BusinessCapability { description relToParent { edges { node { factSheet { id name type } } } } lifecycle { phases { phase startDate } } } } }",
 "variables":{"id":"6a1f…-c3"}}
```

and returns `FactSheet { id: "6a1f…-c3", name: "Customer Analytics", fs_type: "BusinessCapability", rev: 7, fields: {"description": "Insight from customer data"}, relations: {"relToParent": [{ id: "0b2e…-91", name: "Customer", fs_type: "BusinessCapability", rev: None }]}, lifecycle: Some(Lifecycle { phases: [Plan 2026-01-01, Active 2026-06-01] }) }`.

`LeanixAddress::parse("https://xx-1.leanix.net/AcmeWs/dashboard?view=1")` is `LeanixAddress { host: "xx-1.leanix.net", workspace: "AcmeWs" }`, whose `page_url()` is `https://xx-1.leanix.net/AcmeWs/` and whose GraphQL endpoint is `https://xx-1.leanix.net/services/pathfinder/v1/graphql`.

`Patch::add_relation("relToParent", 1, "0b2e…-91")` is `{"op":"add","path":"/relToParent/new_1","value":"{\"factSheetId\":\"0b2e…-91\"}"}`.

## Internal Logic

### 1. Every call

1. **Credential.** `identity.leanix_access()`: `Ok(None)` → `LEANIX_NOT_CONNECTED`. A `CredError` whose code is `CRED_SIGN_IN_REQUIRED` → `LEANIX_SIGN_IN_NEEDED`. Any other retryable code → `LEANIX_UNAVAILABLE`; any other permanent code → `LEANIX_SIGN_IN_NEEDED`. The address is `LeanixAddress { host, workspace }` from the answer.
2. **Pass.** The cache holds `(credential_id, pass: SecretString, renewal_pass: SecretString, expires_at)` and a `renewal_failed_for: Option<CredentialId>` mark, behind one `tokio::sync::Mutex`. A caller takes the lock.
   - The mark equals this credential → `LEANIX_SIGN_IN_NEEDED` at once, with no request and no window.
   - The cache is empty or belongs to another credential → §5 step 1 (read the stored passes), then, when the stored pass is within `RENEW_MARGIN` of its end, §5 steps 2 to 6, while holding the lock.
   - `expires_at − now < RENEW_MARGIN` → §5 steps 2 to 6 while holding the lock. The others wait on the same lock and then find either the fresh pass or the mark: any number of concurrent calls cause one renewal request.
3. **Send** to `address.api_base()` joined with the operation's path. Headers: `Authorization: Bearer <pass>`, `Accept: application/json`; `REQUEST_TIMEOUT`. The body is read up to `MAX_RESPONSE_BYTES`; beyond → `LEANIX_TOO_LARGE`, not retried.
4. **Status, reads** (`data_model`, `fact_sheet`, `fact_sheets`, `bookmarks`, `bookmark`, and the check-only runs of §6.6, which save nothing):
   - 200 → parse (§6, §7). A body that does not parse or lacks a required field → `LEANIX_RESPONSE_INVALID`.
   - 401 (LeanIX answers 401 with an empty body to a request without a valid pass) → drop the cached pass, run §5 steps 2 to 6 once and repeat the request once. A second 401 → `identity.report_refused(credential_id, "LEANIX_SIGN_IN_NEEDED")`, then `LEANIX_SIGN_IN_NEEDED`.
   - 403 → `LEANIX_ACCESS_DENIED`. 404 → `LEANIX_NOT_FOUND` (a missing bookmark answers 404 with `"type": "NotFoundException"`; fixture `rest-bookmark-missing.json`).
   - 429 → wait `Retry-After` (seconds or HTTP date) when present and ≤ `RETRY_AFTER_CAP`, else the `BACKOFF` step. A `Retry-After` above the cap → `LEANIX_THROTTLED` at once. After `READ_ATTEMPTS` → `LEANIX_THROTTLED`.
   - 500, 502, 503, 504, a connection failure or a timeout → retry on `BACKOFF` up to `READ_ATTEMPTS`, then `LEANIX_UNAVAILABLE`.
   - Any other status → `LEANIX_RESPONSE_INVALID`, not retried.
5. **Status, writes** (`create_fact_sheet`, `update_fact_sheet`, `create_bookmark`). A write is never resent once its request may have reached LeanIX:
   - A connection failure that `reqwest` reports as `is_connect()` (no byte was sent) → `NotSent(LEANIX_UNAVAILABLE)`.
   - 401 (LeanIX refused before acting) → §5 steps 2 to 6 once and repeat once. A second 401 → `report_refused`, then `Refused(LEANIX_SIGN_IN_NEEDED)`.
   - 429 → `Refused(LEANIX_THROTTLED)` (LeanIX did not act). It is not waited for, so the person's approval does not hang.
   - 403 → `Refused(LEANIX_ACCESS_DENIED)`; 404 → `Refused(LEANIX_NOT_FOUND)`; 400 → `Refused(LEANIX_REQUEST_REFUSED)`.
   - 200 with a GraphQL `errors` array and no `data` key, or `data` null → `Refused(LEANIX_GRAPHQL_ERROR)` with the first error's `message` cut to 300 chars (SA-LX-4; fixtures `graphql-refused-update.json`, `graphql-refused-create.json`).
   - A timeout after sending, a dropped connection after sending, 500, 502, 503, 504, any other status, or a 200 body that does not parse → `UnknownOutcome`. A 500 is never read as a refusal, even though a malformed bookmark body answers 500 (fixture `rest-bookmark-post-malformed.json`): the adapter only sends bodies `serde_json` serialised, and a 500 does not prove nothing was saved.
6. **Log** `leanix.request` at `debug` with `op` (the constant operation name: `workspace_check`, `data_model`, `fact_sheet`, `fact_sheets`, `check_create_fact_sheet`, `check_update_fact_sheet`, `create_fact_sheet`, `update_fact_sheet`, `bookmarks`, `bookmark`, `create_bookmark`), `status`, `attempt`, `duration_ms`, `host`. Never a header, a body, the pass, a name or a value.

### 2. `LeanixAddress::parse(page_address)` (*replaced by `LeanixSite::parse`, LXA-WS-1, 2026-12-31*)

1. Trim white space. Empty or over `ADDRESS_BYTES` → `LEANIX_ADDRESS_INVALID`.
2. Parse with `url::Url::parse`; a failure → `LEANIX_ADDRESS_INVALID`.
3. The scheme must be `https`; user name, password and any port other than 443 are refused; the host, lower-cased, must match `LEANIX_HOST`. Otherwise `LEANIX_ADDRESS_INVALID`.
4. The first non-empty path segment, percent-decoded, must match `WORKSPACE_NAME`; none → `LEANIX_ADDRESS_INVALID`. Later segments, the query and the fragment are ignored.
5. Return `LeanixAddress { host, workspace }`. No network call and no window happens in this step, so a refused address never opens a window.

### 3. `connect(page_address)` (*amended by LXA-WS-2, 2026-12-31*)

1. §2. Then `identity.leanix_access()`: an active credential with another host or workspace → `LEANIX_ALREADY_CONNECTED`, with no window opened. The same address → continue (a fresh sign-in of the same workspace).
2. `window.sign_in(address.page_url(), SIGN_IN_TIMEOUT)`: `ClosedByPerson` → `LEANIX_SIGN_IN_CANCELLED`; `TimedOut` → `LEANIX_SIGN_IN_FAILED`; `Unavailable` → `LEANIX_WINDOW_UNAVAILABLE`.
3. Read both passes (§5 step 5): either unreadable → `LEANIX_SIGN_IN_FAILED`.
4. **Workspace check** with the pass: `query WorkspaceCheck { allFactSheets(first: 1) { totalCount } }` (fixture `graphql-tenant-check.json`). 401 or 403 → `LEANIX_SIGN_IN_FAILED`; 404 or a name-resolution failure → `LEANIX_ADDRESS_INVALID`; 5xx after retries or another connection failure → `LEANIX_UNAVAILABLE`; a parse failure or missing `totalCount` → `LEANIX_RESPONSE_INVALID`.
5. `identity.save_leanix_address(host, workspace)`: `CRED_DUPLICATE` → `LEANIX_ALREADY_CONNECTED`; another permanent `CredError` → `LEANIX_SIGN_IN_NEEDED`; a retryable one → `LEANIX_UNAVAILABLE`. Nothing is kept unless steps 2 to 4 passed.
6. Put the pass and the renewal pass in the cache under the credential and clear `renewal_failed_for`. The page already holds both in its own storage, so `store_passes` is not called here. Log `leanix.connected` with `host`. Return `LeanixWorkspace { host, workspace }`.

### 4. `sign_in_again()`

1. `identity.leanix_address()` reads the kept address whether or not it is marked as needing sign-in (ID-LX-6). `Ok(None)` → `LEANIX_NOT_CONNECTED`; a `CredError` → `LEANIX_UNAVAILABLE` when retryable, else `LEANIX_SIGN_IN_NEEDED`.
2. Steps 2 to 6 of §3 with that address. `save_leanix_address` with the same address clears the needing-sign-in mark (ID-LX-5).

### 5. Renewal by request

1. **Read the stored passes** (only when the cache is empty or belongs to another credential, for example after a restart of Ordin): `window.read_stored(address.page_url(), RENEW_TIMEOUT)`. The window is never shown by this step, whatever the outcome. Any `WindowError` → step 7 with reason `closed`, `timed_out` or `unavailable`. Read both passes by step 5. A stored pass whose `exp` is further than `RENEW_MARGIN` away goes into the cache and the steps stop here (log `leanix.passes_read` with `host`); otherwise continue with the stored renewal pass.
2. **The request.** `POST address.renewal_url()` (`RENEWAL_PATH`) with `Content-Type: application/x-www-form-urlencoded` and the four form fields of `RENEWAL_FIELDS`: `refresh_token` is the renewal pass held in the cache; `client_id=local`, `grant_type=refresh_token`, and `workspace` set to `address.workspace`. No other header is sent: LeanIX accepts the request with the content type alone (§7.22 step 2a, 2026-12-21); the page's own extra headers (`Accept`, `Cache-Control`, `WWW-Authenticate`, `X-FRONTEND-NAME`, `X-PFWEB-BUILD`, `traceparent`) are not copied. The request carries no `Cookie` header and the adapter keeps no cookie. `RENEW_TIMEOUT`; a single attempt per call. No window is involved.
3. **Answer.**
   - 200 with JSON holding a string `access_token` and a string `refresh_token` → step 4. Other keys (`scope`, `expired`, `token_type`, `expires_in`) are ignored.
   - 400 or 401, or a 200 without `access_token` or without `refresh_token` → step 7 with reason `refused`.
   - A connection failure, a timeout, 429 or a 5xx → `LEANIX_UNAVAILABLE` (retryable); the cache and the mark are left as they were, so the next call asks again.
   - Any other status, or a body that is not JSON → `LEANIX_RESPONSE_INVALID`; the cache is left as it was.
4. **Replace both.** The new pass and the new renewal pass replace the cached ones, because LeanIX rotates the renewal pass on every renewal (SA-LX-12). `expires_at` is the new pass's `exp` (step 5). Log `leanix.pass_renewed` with `host` and `life_s` (`exp − now`).
5. **Reading the passes.** Each must be 1–`PASS_BYTES` bytes and three non-empty `.`-separated segments. The pass's middle segment is base64url-decoded (no padding, no signature check: LeanIX checks the pass, the adapter only reads when it ends) to a JSON object holding a numeric `exp` in seconds since the epoch (SA-LX-2). The renewal pass is only checked for shape; its `exp` is not read. `exp` ≤ now for the pass, or any other failure → unreadable, treated as step 7 with reason `unreadable`.
6. **Write back.** `window.store_passes(address.page_url(), &passes)`, awaited for at most `RENEW_TIMEOUT` (ADR-150 decision 2). A failure or a timeout does not fail the call, because the passes in memory are good: log `leanix.passes_store_failed` with `host` and continue. The window's stored renewal pass is then out of date, and after a restart step 1 finds it refused and ends at step 7.
7. **Refused.** Empty the cache, set `renewal_failed_for = credential_id`, call `identity.report_refused(credential_id, "LEANIX_SIGN_IN_NEEDED")`, log `leanix.renewal_failed` with `host` and `reason` (`refused`, `unreadable`, `closed`, `timed_out`, `unavailable`), and answer `LEANIX_SIGN_IN_NEEDED`. The window is not shown: the person presses **Sign in again** (§4).
8. Passes are never written anywhere but the cache and, by step 6, the window's page storage: not Identity, not a log, a journal entry, an error or a tool result.

### 6. GraphQL

1. Every request is `{"query": <constant document>, "variables": {…}}`. The only text spliced into a document is a `GraphqlName` that passed `GRAPHQL_NAME`. `FactSheetRead.fields`, `relations` and `lifecycle` require `fs_type`; given without it → `LEANIX_ARGUMENT_INVALID`. The adapter sends no introspection query; LeanIX answers one `__type` per introspection request, which matters only to the committed fixtures.
2. `fact_sheet`: the document of the *Example*. The fragment `... on <fs_type> { … }` holds each field name, each relation as `<rel> { edges { node { factSheet { id name type } } } }`, and `lifecycle { phases { phase startDate } }` when asked. With no `fs_type`, only `id name type rev`. `data.factSheet` null → `LEANIX_NOT_FOUND` with LeanIX's first message as `detail`, whether or not `errors` is present (fixture `graphql-fact-sheet-missing.json`); this rule is applied before step 8. `lifecycle: null` → `lifecycle: None` (fixture `graphql-fact-sheet-with-parent.json`). A relation's entries are read from `edges[].node.factSheet`. An entry missing `id`, `name` or `type` → `LEANIX_RESPONSE_INVALID` (SA-LX-6). A lifecycle phase name outside `PhaseName` → `LEANIX_RESPONSE_INVALID`.
3. `fact_sheets`: `query FactSheets($first: Int!, $after: String, $filter: FilterInput!) { allFactSheets(first: $first, after: $after, filter: $filter) { totalCount pageInfo { hasNextPage endCursor } edges { node { id name type rev } } } }`, with `filter = {"facetFilters":[{"facetKey":"FactSheetTypes","operator":"OR","keys":[<fs_type>]}]}` plus `"fullTextSearch": <text>` when given (SA-LX-6; fixtures `graphql-all-fact-sheets.json`, `graphql-fact-sheets-filtered.json`). `next` is `endCursor` when `hasNextPage` is true, else `None`.
4. `create_fact_sheet` (apply): `mutation CreateFactSheet($input: BaseFactSheetInput!, $patches: [Patch]) { createFactSheet(input: $input, patches: $patches) { factSheet { id name type rev } } }` with `input = {"name": <name>, "type": <fs_type>}`. `BaseFactSheetInput.type` is the `FactSheetType` enum; it travels only as a variable, never as a literal in the document, because LeanIX refuses a string literal there (fixture `graphql-refused-create.json`; SA-LX-11). `name` must be 1–255 chars with no control character; else `Refused(LEANIX_ARGUMENT_INVALID)` before sending.
5. `update_fact_sheet` (apply): `mutation UpdateFactSheet($id: ID!, $rev: Long, $patches: [Patch]!) { updateFactSheet(id: $id, rev: $rev, patches: $patches) { factSheet { id name type rev } } }`. `rev` is sent as given; `None` sends `null`. Neither apply document names `validateOnly`.
6. **Check-only runs.** `check_create_fact_sheet` sends `mutation CheckCreateFactSheet($input: BaseFactSheetInput!, $patches: [Patch]) { createFactSheet(input: $input, patches: $patches, validateOnly: true) { factSheet { id rev } } }`; `check_update_fact_sheet` sends `mutation CheckUpdateFactSheet($id: ID!, $rev: Long, $patches: [Patch]!) { updateFactSheet(id: $id, rev: $rev, patches: $patches, validateOnly: true) { factSheet { id rev } } }`, with the same variables and the same local checks as the apply calls. `validateOnly` is a literal `true` in these two documents only (ADR-149). Status follows the read rules of §1.4, because a check-only run saves nothing. A 200 reply:
   - `errors` and no `data` key, or `data` null → `LEANIX_GRAPHQL_ERROR` with the first message ≤ 300 chars as `detail` (fixture `graphql-refused-update.json`).
   - `data.<mutation>.factSheet` present → `CheckedChange { next_rev: factSheet.rev }` (fixture `graphql-check-only-update.json`: `rev` 6 for an item at `rev` 5). The reply has the shape of an applied change; the adapter never returns it as a `FactSheetRef` and never logs it as a write.
   - anything else → `LEANIX_RESPONSE_INVALID`.
7. Writes check before sending: 1–`MAX_PATCHES` patches for an update, and 0–`MAX_PATCHES` for a create, so a create may name only its type and name (user decision 2026-12-21; `leanix_create_fact_sheet` takes 0–50 changes) (else `LEANIX_ARGUMENT_INVALID`, or `Refused(LEANIX_ARGUMENT_INVALID)` for an apply call). A 200 apply reply with `errors` and non-null `data` is treated as applied: the `errors` messages are logged as `leanix.graphql_warning` with their count only.
8. A read that answers 200 with `errors` and no usable `data` → `LEANIX_GRAPHQL_ERROR` with the first message ≤ 300 chars. GraphQL errors are LeanIX's text, never instructions; the LeanIX Service marks them as such.

### 7. REST

1. `data_model`: `GET /services/pathfinder/v1/models/dataModel` (fixture `rest-data-model.json`). The parsed JSON is returned as is.
2. `bookmarks(kind)`: `GET /services/pathfinder/v1/bookmarks` with `bookmarkType=<kind>` when given (query-encoded by `reqwest`). Unwrapping (SA-LX-5): a top-level object with an array `data` (LeanIX answers `{data, status, total, type}`; fixture `rest-bookmarks-reporting.json`) → `data`; a top-level array → itself; else `LEANIX_RESPONSE_INVALID`. Each element must hold string `id` (matching the identifier pattern), `name` and `type`; an element that does not is skipped and counted in `leanix.bookmark_skipped` (count only).
3. `bookmark(id)`: `GET /services/pathfinder/v1/bookmarks/{id}` (fixture `rest-bookmark-one.json`). When the top-level object holds an object `data` with a string `id`, return `data`; else return the top-level object if it holds a string `id`; else `LEANIX_RESPONSE_INVALID`. Every key, `state` included, is kept as received. 404 → `LEANIX_NOT_FOUND`.
4. `create_bookmark(body)`: the body must not hold `id` (else `Refused(LEANIX_ARGUMENT_INVALID)`, nothing sent) and must serialise to ≤ 4 MiB (same code). `POST /services/pathfinder/v1/bookmarks`. The reply is unwrapped as in step 3. LeanIX offers no check-only form for a bookmark, so none is sent (ADR-149).

### 8. `forget_session`

Takes the cache lock, empties it (both passes) and clears `renewal_failed_for`. Then `window.clear_storage()`; a `WindowError` → `LEANIX_WINDOW_UNAVAILABLE` and log `leanix.window_clear_failed`, after the pass is already dropped.

### 9. Reading whole types (LXA-BR-1 to LXA-BR-3) (*added 2026-12-30, ADR-154; Approved by the user 2026-12-30; derivedFromHld: 0.99.46*)

Called by LeanIX Import only (LeanixImport.md LXI-3, LXI-7).

```rust
pub struct BulkRead { pub fs_type: GraphqlName, pub ids: Option<Vec<FactSheetId>> /* 1–500 */, pub fields: Vec<GraphqlName> /* 0–30 */,
    pub relations: Vec<BulkRelation> /* 0–12 */, pub lifecycle: bool, pub relation_dates: bool,
    pub first: u32 /* 1–500 */, pub after: Option<String> /* 1–1,024 */ }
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
    pub async fn bulk_page(&self, req: &BulkRead) -> Result<BulkPage, LeanixError>;
    pub async fn bulk_relation(&self, id: &FactSheetId, fs_type: &GraphqlName, relation: &BulkRelation, relation_dates: bool, first: u32 /* 1–10,000 */)
        -> Result<BulkRelationList, LeanixError>;
}
```

- **LXA-BR-1 A page.** `query BulkPage($first: Int!, $after: String, $filter: FilterInput!) { allFactSheets(first: $first, after: $after, filter: $filter) { totalCount pageInfo { hasNextPage endCursor } edges { node { id name type ... on <fs_type> { <fields> lifecycle { phases { phase startDate } } <relations> } } } } }`, with each relation as `<rel> { totalCount edges { node { id <relation fields> activeFrom activeUntil factSheet { id } } } }`. `activeFrom activeUntil` are there only with `relation_dates`, `lifecycle` only when asked for. The filter is that of §6 step 3, plus `"ids": [...]` when `ids` is given. An argument outside its limit → `LEANIX_ARGUMENT_INVALID`, and nothing is sent.
- **LXA-BR-2 One relation list.** `query BulkRelation($id: ID!, $first: Int!) { factSheet(id: $id) { ... on <fs_type> { <rel>(first: $first) { … } } } }` with the same content of the list.
- **LXA-BR-3 Rules of §1 and §6 that hold.** Both are reads: status, renewal of the pass, waiting and new tries follow §1 step 4, and an `errors` array follows §6. The answer is held to `MAX_RESPONSE_BYTES`; above it `LEANIX_TOO_LARGE`. A node without `id`, `name` or `type`, a relation entry without `id` or `factSheet.id`, or a list without `totalCount` → `LEANIX_RESPONSE_INVALID`. A date is read from the first ten characters; one that is not a date is `None`. The operation names in the log are `bulk_page` and `bulk_relation`. The agents' tools keep their page limit of 100.

```gherkin
Feature: Reading whole types (LXA-BR)
  Scenario: Happy path — a page with relations
    Given a stand-in with two applications, one with three relations
    Then both are returned, with the ids of the relations and of their other ends
  Scenario: Edge case — by id
    When a page is asked for with two ids
    Then the filter holds the type and both ids
  Scenario: Edge case — a phase without a date
    Then the phase is returned with no start date
  Scenario: Error path — over the limit
    Given an answer of more than 8 MiB
    Then LEANIX_TOO_LARGE is returned and it is not asked for again by the adapter
  Scenario: Error path — a page of 501
    Then LEANIX_ARGUMENT_INVALID is returned and nothing was sent
```

## Data Model

N/A — the adapter keeps no tables. The pass and the renewal pass live in memory as `SecretString` and are lost on restart; the adapter writes them back, after every renewal, only into the sign-in window's own page storage (§5 step 6), from which it reads them after a restart (§5 step 1). Identity keeps the address, with no secret (ID-LX-5). The sign-in window's browser storage belongs to the desktop program's window (DSK-LX-2) and is removed by `forget_session`.

## Error Table

| Condition | Code | Retryable | Response to the caller |
|---|---|---|---|
| No LeanIX credential | `LEANIX_NOT_CONNECTED` | no | `LeanixError` |
| Credential marked as needing sign-in, LeanIX refused the renewal request (400, 401 or a reply without a pass), the stored passes could not be read, or a second 401 | `LEANIX_SIGN_IN_NEEDED` | no | `LeanixError`; for a write, `Refused` (`report_refused` called; no window shown) |
| Address not HTTPS, not on `*.leanix.net`, with no workspace segment, over 2,048 bytes; or the workspace answers 404 or does not resolve at connect | `LEANIX_ADDRESS_INVALID` | no | `LeanixError`; no window opened for a parse failure |
| The person closed the sign-in window before signing in | `LEANIX_SIGN_IN_CANCELLED` | no | `LeanixError`; nothing kept |
| The shown window yielded no readable pass within 10 minutes, or the workspace check answered 401 or 403 | `LEANIX_SIGN_IN_FAILED` | no | `LeanixError`; nothing kept |
| The window could not be made or loaded at sign-in, or its storage could not be removed | `LEANIX_WINDOW_UNAVAILABLE` | yes | `LeanixError` |
| Another LeanIX workspace is already connected | `LEANIX_ALREADY_CONNECTED` | no | `LeanixError`; no window opened |
| 403 | `LEANIX_ACCESS_DENIED` | no | `LeanixError`; for a write, `Refused` |
| 404, `data.factSheet` null, or a bookmark `NotFoundException` | `LEANIX_NOT_FOUND` | no | as above |
| 429 after the attempts, or `Retry-After` > 30 s; a 429 on a write | `LEANIX_THROTTLED` | yes | as above |
| 5xx, connection failure or timeout on a read or check-only run after the attempts; connection failure before a write was sent; a renewal request that gets a connection failure, a timeout, 429 or 5xx | `LEANIX_UNAVAILABLE` | yes | `LeanixError`; for a write, `NotSent` |
| 400 on a write | `LEANIX_REQUEST_REFUSED` | no | `Refused` |
| GraphQL `errors` with no usable `data` on a read, a check-only run or a write | `LEANIX_GRAPHQL_ERROR` | no | `detail` = LeanIX's first message, ≤ 300 chars |
| Body over 8 MiB | `LEANIX_TOO_LARGE` | no | `LeanixError` |
| Unparseable body, missing required field, unknown phase name, other status; a renewal reply that is not JSON or has another status | `LEANIX_RESPONSE_INVALID` | no | `LeanixError` |
| Invalid name, path, patch count, patch value size, `fields` without `fs_type`, bookmark body with `id` or over 4 MiB | `LEANIX_ARGUMENT_INVALID` | no | `LeanixError`; for a write, `Refused` (nothing sent) |
| A write's request may have reached LeanIX and no answer was read, including a 500 | `LEANIX_UNKNOWN_OUTCOME` | no | `WriteError::UnknownOutcome` |

## Acceptance Criteria (Gherkin)

Tests use wiremock for LeanIX (the API and the renewal address) and `FakeSignInWindow`, a test double of `SignInWindow` that answers scripted passes or a `WindowError`, records whether it was shown and records every `read_stored` and `store_passes` call. Fixtures are the committed files in `crates/ordin-leanix/tests/fixtures/`.

```gherkin
Feature: LeanIX Adapter

  Scenario: Happy path — the address names the host and the workspace, and every request goes there with the pass
    Given a FakeSignInWindow answering a pass "eyJ.PASS-1.sig" whose exp is 3600 s from now and a renewal pass "eyJ.RENEW-1.sig"
    And wiremock answering the workspace check with graphql-tenant-check.json
    When connect("https://xx-1.leanix.net/AcmeWs/dashboard") is called
    Then the window was shown once at "https://xx-1.leanix.net/AcmeWs/"
    And save_leanix_address is called once with host "xx-1.leanix.net" and workspace "AcmeWs"
    And every later GraphQL request goes to "https://xx-1.leanix.net/services/pathfinder/v1/graphql" with "Authorization: Bearer eyJ.PASS-1.sig"

  Scenario Outline: Error path — a bad address is refused before any window opens
    When connect("<address>") is called
    Then the result is LEANIX_ADDRESS_INVALID
    And the FakeSignInWindow was never shown
    Examples:
      | address                                  |
      | http://xx-1.leanix.net/AcmeWs/           |
      | https://xx-1.example.com/AcmeWs/         |
      | https://xx-1.leanix.net/                 |
      | https://user@xx-1.leanix.net/AcmeWs/     |
      | https://xx-1.leanix.net:8443/AcmeWs/     |

  Scenario: Error path — the person closes the sign-in window
    Given a FakeSignInWindow answering ClosedByPerson
    When connect("https://xx-1.leanix.net/AcmeWs/") is called
    Then the result is LEANIX_SIGN_IN_CANCELLED
    And save_leanix_address is never called

  Scenario: Edge case — twenty concurrent calls within the renewal margin cause one renewal request
    Given a connected adapter whose pass expires in 240 s and whose renewal pass is "eyJ.RENEW-1.sig"
    And wiremock answering the renewal address with 200, access_token "eyJ.PASS-2.sig" and refresh_token "eyJ.RENEW-2.sig" after 200 ms
    When 20 fact_sheet calls start at the same time
    Then the renewal address receives exactly 1 request
    And all 20 API requests carry "Authorization: Bearer eyJ.PASS-2.sig"
    And the FakeSignInWindow was never shown

  Scenario: Happy path — the renewal request has the page's shape and no cookie
    Given a connected adapter whose pass expires in 240 s and whose renewal pass is "eyJ.RENEW-1.sig"
    When fact_sheet is called
    Then the renewal request is a POST to "https://xx-1.leanix.net/services/mtm/v1/oauth2/token"
    And its Content-Type is "application/x-www-form-urlencoded"
    And its form holds the fields refresh_token, client_id, grant_type and workspace, with refresh_token "eyJ.RENEW-1.sig"
    And its form field client_id is "local", grant_type is "refresh_token" and workspace is "AcmeWs"
    And it carries no header other than Content-Type that the adapter sets
    And it carries no Cookie header

  Scenario: Happy path — a renewal rotates the renewal pass and writes both back to the window
    Given a connected adapter whose renewal pass is "eyJ.RENEW-1.sig"
    And wiremock answering the renewal address with access_token "eyJ.PASS-2.sig" and refresh_token "eyJ.RENEW-2.sig"
    When the pass is renewed and a second renewal is due
    Then the second renewal request sends refresh_token "eyJ.RENEW-2.sig"
    And store_passes was called after each renewal with the new pass and the new renewal pass

  Scenario: Edge case — the pass is reused until the renewal margin
    Given a pass whose exp is 10:00:00 + 3600 s, taken at 10:00:00
    When calls are made at 10:30:00 and 10:54:59
    Then the renewal address receives no request
    And a call at 10:55:01 first sends one renewal request

  Scenario: Error path — a refused renewal asks for sign-in without showing a window
    Given a connected adapter whose pass expires in 60 s
    And wiremock answering the renewal address with 401
    When fact_sheet is called
    Then the result is LEANIX_SIGN_IN_NEEDED
    And report_refused is called once with "LEANIX_SIGN_IN_NEEDED"
    And the FakeSignInWindow was never shown
    And a second fact_sheet call answers LEANIX_SIGN_IN_NEEDED without sending a renewal request

  Scenario: Error path — a renewal reply without a pass is a refusal
    Given wiremock answering the renewal address with 200 and no access_token
    When fact_sheet is called with the pass due for renewal
    Then the result is LEANIX_SIGN_IN_NEEDED
    And the cache holds no pass

  Scenario: Error path — a renewal that cannot reach LeanIX does not ask for sign-in
    Given wiremock answering the renewal address with 503
    When fact_sheet is called with the pass due for renewal
    Then the result is LEANIX_UNAVAILABLE
    And report_refused is never called
    And the next call sends a renewal request again

  Scenario: Happy path — after a restart the adapter reads the stored passes and carries on without a sign-in
    Given an adapter with an empty cache and a FakeSignInWindow whose read_stored answers a pass expiring in 1800 s
    When fact_sheet is called
    Then read_stored was called once and the window was never shown
    And the renewal address receives no request
    And the API request carries the stored pass

  Scenario: Error path — after a restart a stored renewal pass that LeanIX refuses asks for sign-in
    Given an adapter with an empty cache and a FakeSignInWindow whose read_stored answers an expired pass
    And wiremock answering the renewal address with 400
    When fact_sheet is called
    Then the result is LEANIX_SIGN_IN_NEEDED
    And the FakeSignInWindow was never shown

  Scenario: Error path — a window that holds no stored passes asks for sign-in
    Given an adapter with an empty cache and a FakeSignInWindow whose read_stored answers Unavailable
    When fact_sheet is called
    Then the result is LEANIX_SIGN_IN_NEEDED
    And the FakeSignInWindow was never shown

  Scenario: Edge case — a failed write-back does not fail the call
    Given a renewal that succeeds and a FakeSignInWindow whose store_passes answers TimedOut
    When fact_sheet is called
    Then the call succeeds with the new pass
    And "leanix.passes_store_failed" is logged

  Scenario: Happy path — sign in again clears the need
    Given LeanIX marked as needing sign-in for "xx-1.leanix.net" and "AcmeWs"
    When sign_in_again is called and the FakeSignInWindow answers a pass and a renewal pass
    Then the window was shown at "https://xx-1.leanix.net/AcmeWs/"
    And save_leanix_address is called with the same address
    And the next fact_sheet call succeeds

  Scenario: Error path — the pass never leaves memory
    Given a connected adapter with pass "eyJ.SECRET-PASS.sig" and renewal pass "eyJ.SECRET-RENEWAL.sig"
    When every error of this table is formatted with {:?} and {}, the tracing output of a failing call and of a renewal is captured, and every result is serialised
    Then "SECRET-PASS", "SECRET-RENEWAL" and "Bearer" appear in none of them
    And the Identity credential row, the journal and the database hold neither pass

  Scenario: Happy path — a check-only run reports the next revision and saves nothing
    Given wiremock answering graphql-check-only-update.json
    When check_update_fact_sheet(id, Some(5), [one replace patch]) is called
    Then the request's document contains "validateOnly: true"
    And the result is CheckedChange { next_rev: Some(6) }

  Scenario: Error path — a refused check-only run returns LeanIX's message
    Given wiremock answering graphql-refused-update.json with status 200
    When check_update_fact_sheet is called
    Then the result is LEANIX_GRAPHQL_ERROR with detail starting "Validation error (UnknownArgument@[updateFactSheet])"

  Scenario: Happy path — an apply request never carries the check-only flag
    When update_fact_sheet(id, Some(5), the same patch) is called
    Then the request's document does not contain "validateOnly"
    And its variables hold the same patches as the check-only run

  Scenario: Error path — a missing Fact Sheet is not found, not a GraphQL error
    Given wiremock answering graphql-fact-sheet-missing.json
    When fact_sheet is called
    Then the result is LEANIX_NOT_FOUND

  Scenario: Edge case — a null lifecycle reads as none
    Given wiremock answering graphql-fact-sheet-with-parent.json
    When fact_sheet is called with lifecycle true
    Then the Fact Sheet's lifecycle is None and its relToParent holds one entry

  Scenario: Error path — a missing bookmark is not found
    Given wiremock answering rest-bookmark-missing.json with status 404
    When bookmark is called
    Then the result is LEANIX_NOT_FOUND

  Scenario: Error path — a 500 on a bookmark POST is an unknown outcome, sent once
    Given wiremock answering rest-bookmark-post-malformed.json with status 500
    When create_bookmark is called
    Then the result is WriteError::UnknownOutcome
    And the stub receives exactly 1 request

  Scenario: Happy path — a patch value is sent as JSON text and a remove has no value
    When Patch::replace_json("/description", {"text":"a"}) is built
    Then its value is the string "{\"text\":\"a\"}"
    And Patch::remove("/description") serialises to {"op":"remove","path":"/description"}

  Scenario: Happy path — paging follows cursors to the end
    Given three stub pages with endCursor "c1", "c2" and hasNextPage false on the third
    When fact_sheets is called with after None, then "c1", then "c2"
    Then the stub receives after null, "c1" and "c2" once each
    And the third page's next is None

  Scenario: Edge case — Retry-After is honoured on a read
    Given the first GraphQL reply is 429 with "Retry-After: 2" and the second is 200
    When fact_sheet is called
    Then the second request leaves at least 2 seconds after the first

  Scenario: Error path — a write whose connection drops after sending is not resent
    Given the GraphQL endpoint accepts the request and closes the connection without answering
    When update_fact_sheet is called
    Then the result is WriteError::UnknownOutcome
    And the stub receives exactly 1 request

  Scenario: Happy path — disconnecting removes the window's storage
    When forget_session is called
    Then the FakeSignInWindow's clear_storage was called once
    And the next call runs read_stored before any request
```

## Performance / Security / Observability

- **Performance:** the adapter adds ≤ 20 ms p95 to LeanIX's own response time for a body ≤ 1 MiB (JSON parse and copy), measured in the wiremock tests. One pass serves every call until `RENEW_MARGIN`; any number of concurrent calls cause at most one renewal request. A renewal request, a `read_stored` and a `store_passes` each wait at most `RENEW_TIMEOUT` (30 s). Memory per call is bounded by `MAX_RESPONSE_BYTES` (8 MiB).
- **Security:** HTTPS only, through rustls. The pass and the renewal pass are `SecretString`s in the adapter's memory; `Debug` on every type that holds them prints `[redacted]`. Neither pass, nor any `Authorization` value, nor the renewal request's form, nor any request or response body, appears in a log, an error, a journal entry, a database row, a setting or a tool result. The adapter writes the passes nowhere but the sign-in window's own page storage (ADR-150 decision 2), under the two keys the LeanIX page uses, and that storage is the web view's own and is removed on Disconnect. The renewal request carries no cookie and goes only to the host of the checked address. Requests go only to the host of the checked address. GraphQL documents are constants with only pattern-checked names spliced in. Values travel as variables. LeanIX text (GraphQL messages, names, bookmark state) is content, never instructions. The adapter never shows the sign-in window except from `connect` and `sign_in_again`, which the person starts.
- **Observability:** log events `leanix.request` (`op`, `status`, `attempt`, `duration_ms`, `host`), `leanix.pass_renewed` (`host`, `life_s`), `leanix.renewal_failed` (`host`, `reason`: `refused`, `unreadable`, `closed`, `timed_out`, `unavailable`), `leanix.passes_read` (`host`), `leanix.passes_store_failed` (`host`), `leanix.connected` (`host`), `leanix.window_clear_failed`, `leanix.graphql_warning` (`count`), `leanix.bookmark_skipped` (`count`). Trace span `leanix.call` with `op`.

## Gaps

None open. *G-LX-1 (the values and the required headers of the renewal request) closed 2026-12-21 by Playbook §7.22 step 2a: `client_id=local`, `grant_type=refresh_token`, `workspace` = the workspace name; only `Content-Type` is required. Recorded in §5 step 2 and `RENEWAL_FIELDS`.*

How the desktop program's window reads and writes the passes is settled in OrdinDesktop.md DSK-LX-2 (G-DSK-LX-1, closed). The response shapes the vendor does not document are assumptions SA-LX-1 to SA-LX-12, checked by the recorded fixtures or by §7.22 steps 1 and 2a.

## Amendment 2026-12-31 — The workspace comes from the signed-in page (LXA-WS-1 to LXA-WS-4) (Approved 2026-12-31)

> **Status:** Approved by the user 2026-12-31 ("can you ensure that this does not happen again?", and the request to bring the documentation up to date before the release). Source: the address in a person's browser held only the host, so the workspace name could not be taken from it and the sign-in never ended. **Mode:** code-evidence. **derivedFromHld:** 0.99.50. Amends the Public Interface, §2, §3, §4, §5 step 1 and the Error Table. Counterparts: OrdinDesktop.md DSK-LX-4; phase-1-analysis.md SA-LX-1, SA-LX-9. The rest of this file stays in force.

- **LXA-WS-1 The address gives the host, and at most a hint.** `LeanixSite { host: String, workspace_hint: Option<String> }` with `LeanixSite::parse(page_address: &str) -> Result<LeanixSite, LeanixError>` replaces `LeanixAddress::parse`. The checks of §2 on length, scheme, user name, port and host stand. The first path segment that is not empty, percent-decoded, is the hint when it matches `WORKSPACE_NAME`; otherwise the hint is `None` and the address is still accepted. `LeanixSite::page_url()` is `https://{host}/{hint}/`, or `https://{host}/` without a hint. `LeanixAddress { host, workspace }` stays, for a workspace that is known, with `page_url`, `api_base` and `renewal_url`.
- **LXA-WS-2 Connecting.**
  1. A kept credential with another host, or with a workspace that differs from the hint (compared without case), → `LEANIX_ALREADY_CONNECTED`, with no window opened.
  2. After the sign-in, the workspace is `CapturedPasses.workspace`. A name that does not match `WORKSPACE_NAME` → `LEANIX_SIGN_IN_FAILED`.
  3. When a credential is kept, the page's workspace must be the kept one, compared without case, and the kept spelling stays; another → `LEANIX_ALREADY_CONNECTED`, and nothing is kept. `sign_in_again` follows the same rule.
  4. Then §3 steps 3 to 6 follow, with the workspace of this step.
- **LXA-WS-3 Types of the window.** `CapturedPasses` gains `pub workspace: String`, the name as LeanIX writes it; `Debug` shows it and redacts both passes. `WindowError` gains `Unreadable`: the person is signed in, and the page keeps its passes in a way ordin can't read. `sign_in` answering `Unreadable` → `LEANIX_SIGN_IN_FAILED`; `read_stored` answering it → the refusal of §5 step 7 with reason `unreadable`.
- **LXA-WS-4 Stored passes belong to the workspace.** Passes that `read_stored` answers for another workspace than the kept one are not used: the refusal of §5 step 7.

| Condition | Code | Retryable | Result |
|---|---|---|---|
| The person signed in to another workspace than the kept one | `LEANIX_ALREADY_CONNECTED` | no | `LeanixError`; the kept connection stays |
| The page's workspace name is not a `WORKSPACE_NAME`, or its passes can't be read | `LEANIX_SIGN_IN_FAILED` | no | `LeanixError`; nothing kept |

```gherkin
Feature: The workspace comes from the signed-in page (LXA-WS-1 to LXA-WS-4)
  Scenario: Happy path — an address with only the host
    When connect is called with "https://xx-1.leanix.net" and the page names "AcmeWs"
    Then the address kept is host "xx-1.leanix.net" and workspace "AcmeWs"
  Scenario: Edge case — the first path segment is not the workspace
    When the address holds another word there and the page names "AcmeWs"
    Then workspace "AcmeWs" is kept
  Scenario: Error path — signing in again to another workspace
    Given "AcmeWs" is connected
    When Sign in again ends in a page that names "OtherWs"
    Then the answer is LEANIX_ALREADY_CONNECTED and "AcmeWs" stays connected
  Scenario: Error path — passes ordin can't read
    When the window answers Unreadable
    Then connect answers LEANIX_SIGN_IN_FAILED and nothing is kept
```

**Gaps:** None.
