# SPEC: Team Knowledge Server

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Approved by the user 2026-12-24 (added 2026-12-22, ADR-151, decision 128; supersedes KnowledgeQueryServer.md and KnowledgeReader.md). G-TKN-1 closed 2026-12-24 (ADR-151 note of 2026-12-24).
> **Mode:** greenfield
> **derivedFromHld:** 0.99.26
> **Crate:** `ordin-team-knowledge-server` · **Build phase:** 8 · **Programs:** T · **Build switch:** `team-knowledge-server`
> **Dependencies:** Team Server, Memory Service (knowledge scope), Knowledge Service, Source Access, Journal, Telemetry
>
> **Deprecated 2026-12-28, to be removed** (decision 149, ADR-151 note of 2026-12-28 on sharing through a repository; approved by the user 2026-12-28). It runs on the team server and goes with it. Its code is built and tested until it is removed; nothing new is added.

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

The Team Knowledge Server is knowledge on a team server (ADR-151 item 10). It reads the sources an owner lists for a team — Git repositories, Confluence spaces, SharePoint libraries — into the team's memory graph, re-reading a source only when a question needs it and the source has changed since it was last read (**on-demand refresh**). It answers members' questions with a merged, ranked, sourced answer by 1 s and sends **More found** until 5 s, answers every member of the team alike from sources they may all read, may ask other team servers as proxies, and serves a read-only MCP endpoint to outside tools. It replaces the answering side of ADR-113 (the Knowledge Query Server and Knowledge Reader, never built); the desktop's Knowledge Query Client stays and is pointed at team servers.

## Approach

The question path is the Knowledge Query Server's search over a graph already built, with its deadlines, kept unchanged; what changes is when the graph is built. Instead of the Knowledge Reader's 15-minute duty, each question first asks every in-scope source for its head (latest commit for Git, latest modified time for Confluence and SharePoint) with a 300 ms budget; unchanged sources answer from the graph, changed ones are re-read for their changed documents only, in the background, while the answer by 1 s is sent from the current graph and the refreshed results follow as **More found**. Access follows the owner's statement that every member may read a source (ADR-151 note of 2026-12-24), so no person is checked at a source. Rejected: *keep the 15-minute duty* (the user chose on-demand refresh, ADR-151 item 10); *re-read whole sources on change* (R-148).

Error prefix `TKN_`. The desktop-facing codes of the Knowledge Query Client (`KQ_*`) are kept for compatibility where the meaning is the same.

## Shared Context

### Knowledge Query Client routes (KnowledgeQueryClient.md; copied)

`POST /v1/knowledge/query` (`Accept: text/event-stream`, bearer), `GET /v1/knowledge/about`, `GET /v1/knowledge/contents`, `GET /v1/knowledge/changes` (SSE `repository_moved`), `POST /v1/knowledge/accounts`. On a team server the bearer is the desktop key of the member's pairing, and every route also takes `team_id` (query parameter `team`).

### Team Server (TeamServer.md; copied)

`role_of(team, pairing) -> Option<TeamRole>`; `register_function(policy)` with `TeamFunction::Knowledge` (team pages travel as workspace items, so this function's policy only records source changes in Team activity); membership checked on every call (`TSRV_NOT_A_MEMBER`, `TSRV_ROLE_REFUSED`).

### Deadlines (07 — Latency of knowledge answers; copied)

First answer by 1 s; **More found** until 5 s naming what did not answer in time; a backup proxy asked after 300 ms; hop budget 1 by default; visited list stops loops; no model call on a question's path.

## Public Interface

| Command / route | Input | Result | Lowest role |
|---|---|---|---|
| `team_knowledge.sources` | `{ team_id }` | `Vec<KnowledgeSource>` | reader |
| `team_knowledge.add_source` | `{ team_id, source: SourceSpec, readable_by_every_member: bool }` | `KnowledgeSource` | owner |
| `team_knowledge.remove_source` | `{ team_id, source_id }` | `{}` | owner |
| `team_knowledge.set_nightly_check` | `{ team_id, on: bool }` | `{}` | owner |
| `POST /v1/knowledge/query?team=` | as the Knowledge Query Client sends | SSE `answer`, `more_found`, `done` | reader |
| MCP endpoint `/v1/knowledge/mcp?team=` | MCP streamable HTTP, tools `search`, `get_document` | read-only | reader |

```rust
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceSpec { Git { url: String, branch: String }, Confluence { site: String, space: String },
    SharePoint { site: String, library: String } }
pub struct KnowledgeSource { pub id: KnowledgeSourceId, pub spec: SourceSpec, pub last_head: Option<String>,
    pub last_read_at: Option<Timestamp>, pub readable_by_every_member: bool }
```

### Example

A question naming repository `platform-docs` after one commit changing 3 of 900 documents: the head check sees a new commit (120 ms); the answer by 1 s comes from the current graph; the 3 documents are re-read (2.1 s) and their results arrive as `more_found` at 2.4 s; `done` at 2.4 s.

## Internal Logic

1. **Scope.** From the question's terms and the team's table of contents, pick the sources in scope (at most 20).
2. **Head check.** For each source in scope, in parallel with a 300 ms budget, fetch its head through Source Access. Unchanged → answer from the graph. Changed → queue a refresh of that source. A head check that fails or times out → answer from the graph and name the source as "not refreshed" in `done`.
3. **Answer.** Search the team's memory graph with the existing ranking; check per-document access (step 5); send `answer` by 1 s.
4. **Refresh.** For a changed Git source, list files changed between `last_head` and the new head; for Confluence and SharePoint, list documents modified since `last_read_at`. Read only those documents into the graph through the Knowledge Service's reading of the Open Knowledge Format and plain documents; set `last_head`, `last_read_at`. One refresh per source at a time; a question arriving during a refresh waits for it within its own deadline. Results found by 5 s are sent as `more_found`.
5. **Who sees what** (ADR-151 note of 2026-12-24).
   a. The asker is the key of an active pairing with a role in the team, checked on every request through `role_of`; the end of the pairing or of the membership ends access within 2 s. No statement about who is asking is accepted.
   b. Every member receives the same answer. `add_source` with `readable_by_every_member = false`, or with a `SharePoint` spec, is refused with `TKN_SOURCE_NEEDS_PER_PERSON`. The statement is kept with the owner's computer name and the time, and `sources` shows both to every member.
   c. A Confluence page with a view restriction, its own or inherited, is not read. A Git repository is read whole.
   d. `remove_source` deletes the source's facts before it answers.
   e. A source that refuses the server's credential, or no longer exists, stops answering: its facts are withheld until a read succeeds. A source that is only unreachable or slow still answers from the graph and is named in `done.not_refreshed`.
6. **Proxies.** A team server pairs with another team server as a member of a reader team (A-75) and asks it as ADR-113 items 4, 7 and 11 describe: deadline, hop budget, visited list.
7. **Nightly check.** When the owner switches it on, at 02:00 server time run the head check and refresh for every source; otherwise nothing is read on a clock.
8. **Writing.** The function writes its own graph and cache only; it never writes to a source.

## Data Model

```sql
-- module team_knowledge_server, migration 1 (PostgreSQL)
CREATE SCHEMA team_knowledge;
CREATE TABLE team_knowledge.sources (team_id UUID NOT NULL, id UUID NOT NULL, spec JSONB NOT NULL,
  readable_by_every_member BOOLEAN NOT NULL, last_head TEXT, last_read_at TIMESTAMPTZ, PRIMARY KEY (team_id, id));
CREATE TABLE team_knowledge.settings (team_id UUID PRIMARY KEY, nightly_check BOOLEAN NOT NULL DEFAULT FALSE);
-- the graph itself is the Memory Service's PostgreSQL store, knowledge scope, one scope per team
```

## Error Table

| Condition | Status | Code | Response Body |
|---|---|---|---|
| Per-person source added with pairing only | 409 | `TKN_SOURCE_NEEDS_PER_PERSON` | `{"code":"TKN_SOURCE_NEEDS_PER_PERSON","message":"…"}` |
| Source address invalid | 400 | `TKN_SOURCE_INVALID` | same shape |
| Unknown source id | 404 | `TKN_SOURCE_UNKNOWN` | same shape |
| A team with 50 sources adds another (TKN-BD-21) | 409 | `TKN_SOURCES_TOO_MANY` | same shape |
| Function switched off | 409 | `TSRV_FUNCTION_OFF` | as Team Server |
| Not a member / role too low | 403 | `TSRV_NOT_A_MEMBER` / `TSRV_ROLE_REFUSED` | as Team Server |
| Source unreachable during refresh | — (answer still sent) | `TKN_SOURCE_UNREACHABLE` in `done.not_refreshed` | SSE `done` field |

## Acceptance Criteria (Gherkin)

```gherkin
Feature: Team Knowledge Server

  Scenario: Happy path — unchanged source, no read
    Given a Git source read at commit c1 and still at c1
    When a member asks a question about it
    Then no document is read and the answer arrives by 1 s

  Scenario: Changed source, only changed documents read
    Given a commit c2 changing 3 documents
    When the next question names that source
    Then exactly 3 documents are read and their results follow as more_found

  Scenario: Edge case — a slow refresh returns More found
    Given a refresh that takes 3 s
    When a member asks
    Then an answer is sent by 1 s from the current graph and more_found follows before 5 s

  Scenario: Error path — a restricted page is left out
    Given a Confluence space in which one page has a view restriction
    When the space is read and a member asks about that page
    Then the page was not read and is absent from the answer

  Scenario: Error path — a source that refuses the server is withheld
    Given a source read earlier whose credential is now refused
    When a member asks a question about it
    Then none of its documents are in the answer and done names it

  Scenario: Every member receives the same documents
    Given an owner and a reader of the team
    When both ask the same question
    Then both answers name the same documents

  Scenario: Error path — a removed member is refused
    Given a member removed from the team
    When their desktop asks
    Then the answer is TSRV_NOT_A_MEMBER

  Scenario: Error path — pairing-only team adds a per-person source
    When the owner adds a source with readable_by_every_member false
    Then the answer is TKN_SOURCE_NEEDS_PER_PERSON
```

## Performance / Security / Observability

- **Performance:** first answer by 1 s, **More found** until 5 s (07); head checks within 300 ms per source; no model call and no full re-read on a question's path.
- **Security:** pairing-signed members only, checked per call; access as Internal Logic 5; content is data, never instructions; read-only toward sources.
- **Observability:** metrics `team_knowledge_head_checks_total{outcome}`, `team_knowledge_documents_read_total`, `team_knowledge_answer_seconds`; log fields `team_id`, `source_id`, `changed_documents`; spans `knowledge.head_check`, `knowledge.refresh`, `knowledge.answer`.

## Gaps

- **G-TKN-1 — closed 2026-12-24** by the user's decision that everyone in the team sees the same documents (ADR-151 note of 2026-12-24; Internal Logic 5).

## Amendment 2026-12-24 — What the build needs (TKN-BD-1 to TKN-BD-9) (ADR-151)

> **Status: Approved by the user 2026-12-24.** derivedFromHld: 0.99.26. The spec above names a component that was never built (Source Access), relies on a model the team server does not have, and does not say how the server signs in to a private source. These assertions settle that.

- **TKN-BD-1 — the server's own sign-in to a source.** The person who runs the server adds a credential there: `setup source-credential add NAME --kind git|confluence`, which reads the token from standard input, never from an argument; `setup source-credential list` names them and `remove NAME` deletes one. Tokens are kept in the Identity Service's PostgreSQL store. `add_source` may name a credential; an owner sees names and never a token. No desktop sends a token to the server. A source with no credential is read without signing in, as a public repository is.
- **TKN-BD-2 — no Source Access.** This crate reads the sources itself, read-only: Git through a bare clone below `<data root>/team-knowledge/`, with fetch refspecs only; Confluence through its REST interface.
- **TKN-BD-3 — addresses.** `https` only, without user information. A loopback or link-local address, before or after name resolution, and a redirect to another host are refused with `TKN_SOURCE_INVALID`. A credential is sent only to the host of its source.
- **TKN-BD-4 — documents without a model.** The team server has no model. A page in the Open Knowledge Format is read by its sections. Any other `.md`, `.markdown` or `.txt` document is split at its headings into passages of at most 2,000 characters, kept word for word. Other files are not read. Limits: 1 MiB for each document and 5,000 documents for each source; what is left out is counted in `sources`.
- **TKN-BD-5 — Confluence restrictions.** A page's restrictions can change without its modified time changing. The restrictions of the Confluence pages behind an answer are therefore checked again before the answer is sent, within its deadline and remembered for 60 s. A page now restricted, or not checked in time, is left out.
- **TKN-BD-6 — first read.** `add_source` answers at once and the first read runs in the background. `KnowledgeSource` gains `state` (`reading`, `ready`, `refused`, `unreachable`), `documents`, `left_out`, `stated_by` and `stated_at`.
- **TKN-BD-7 — how a desktop asks.** The Knowledge Query Client asks each connected team server that has the function `knowledge` on, beside its other connections, with the desktop key the Server Connector holds. Its results join a recall as **More found** results do now.
- **TKN-BD-8 — screens.** In Settings › Servers, an owner's team has a ⋯ menu with **Knowledge sources…**: the list of sources with their state, who stated that everyone may read each and when, and the actions **Add a source…** and **Remove…**. **Add a source…** has the tick box "Everyone in this team, now and later, may read all of it", without which **Add** stays off. Members see the same list without the actions. `setup team invite` prints the team's sources before the pairing line.
- **TKN-BD-9 — left for later.** Proxies to other team servers (Internal Logic 6) and the MCP endpoint for outside tools are not built now. An outside tool has no pairing, so the endpoint needs a sign-in of its own that no design describes yet.

```gherkin
Feature: Team Knowledge Server, build amendment (TKN-BD)

  Scenario: Happy path — a private repository
    Given a credential "docs" added on the server
    When an owner adds a private repository naming "docs"
    Then its documents are read and a member's question is answered from them
    And no command answers the token

  Scenario: Edge case — a page restricted after it was read
    Given a Confluence page read earlier and restricted since
    When a member asks about it
    Then the page is absent from the answer

  Scenario: Error path — an address on the server itself
    When an owner adds a source at https://127.0.0.1/repo.git
    Then the answer is TKN_SOURCE_INVALID and nothing is fetched
```

**Gaps:** None.

## Amendment 2026-12-24 (2) — What was found while building (TKN-BD-10 to TKN-BD-21) (ADR-151)

> **Status: Approved by the user 2026-12-25.** derivedFromHld: 0.99.26. The build follows these assertions. Each settles a contradiction or a silence of the text above.

- **TKN-BD-10 — where the passages are kept.** The passages are rows of this module's own PostgreSQL tables, `team_knowledge.documents` and `team_knowledge.passages`, found with PostgreSQL's full-text search, in which a rarer word of the question weighs more. The Memory Service is not used, because it refuses to work without a model and the team server has none (TKN-BD-4). This replaces "the Memory Service's PostgreSQL store" in the Data Model, Internal Logic 3 and 4, and the Memory Service and Knowledge Service in the dependencies.
- **TKN-BD-11 — a credential is for one host.** `setup source-credential add NAME --kind git|confluence --host HOST` fixes the kind and the host when the credential is added. A source of another kind or at another host that names it is refused with `TKN_SOURCE_INVALID`. Without this an owner could name the credential on an address of their own and receive the token. A credential works for the owner of any team on the server who knows its name.
- **TKN-BD-12 — where a token is kept.** The Identity Service's secret store, under `knowledge-source-<name>`, through `save_source_token`, `source_token` and `remove_source_token`, which the desktop program refuses with `CRED_FLOW_NOT_OFFERED`. The name, kind and host are in `team_knowledge.source_credentials`. A token is written `user:token` or as the token alone.
- **TKN-BD-13 — names on the stream.** The first event is `result`, the name the Knowledge Query Client reads, not `answer`. `done` carries `not_refreshed: [{ source, code }]`.
- **TKN-BD-14 — adding a source twice.** `add_source` for a place the team has already replaces its statement and its credential and keeps its id.
- **TKN-BD-15 — the nightly check reads the list whole.** It lists each source completely, so that a deleted page and a lifted restriction are found.
- **TKN-BD-16 — limits of a read.** A redirect is followed within the same host, scheme and port, at most 3 times. One Git read is at most 1 GiB.
- **TKN-BD-17 — how a desktop reaches it.** The Remote API serves `POST /v1/knowledge/query` on a team-profile server only, with the key check and the request rate of a command, a body of at most 64 KiB, and refusals with the status of their registry row. The Knowledge Query Client takes the team servers through a `TeamServersToAsk` that the desktop implements over the Server Connector. Every recall of any workspace on that desktop that asks beyond the workspace is sent to every team whose server has `knowledge` on. A server that answers `TSRV_FUNCTION_OFF` is reported nowhere. The Memory Service keeps a recall open for **More found** until the last batch, not only while a source is unanswered.
- **TKN-BD-18 — what the address check does not cover.** The Git library resolves the host's name itself. The check of TKN-BD-3 runs just before each fetch, not on the connection, so a name whose address changes between the two is not caught for Git. Confluence is checked on the connection.
- **TKN-BD-19 — one reading of an address.** An address that contains a backslash, an `@`, white space or a control character is refused with `TKN_SOURCE_INVALID`: two programs may read the host of such an address differently, and the server's token would go to the second one's host. The Git library is given the address as it was checked, not as it was typed, and a token is handed to it only for the source's own host and port.
- **TKN-BD-20 — a source made to harm the server.** The list of a repository's files stops at 64 folders deep, 200,000 entries or a folder list of 16 MiB. A repository beyond that is not read and its state is `unreachable`. The Git library waits at most 10 s to connect and 30 s for each answer. The program stops within 5 s of its last command even when a Git read still waits.
- **TKN-BD-21 — what one team may take.** At most 50 sources for each team, else `TKN_SOURCES_TOO_MANY` (409). At most 4 Git reads at a time for each team. For each source at most 256 MiB of text in one read, and for each document at most 2,000 passages; what is beyond is counted in `left_out`. A clone over 2 GiB is deleted and made again before the next fetch.

```gherkin
Feature: Team Knowledge Server, found while building (TKN-BD-10 to TKN-BD-21)

  Scenario: Error path — a credential named on another host
    Given a credential "docs" for git.example.org
    When an owner adds a source at another host naming "docs"
    Then the answer is TKN_SOURCE_INVALID and the token is sent nowhere

  Scenario: Error path — an address two programs read differently
    When an owner adds a source at https://git.example.org\@elsewhere.example/docs.git
    Then the answer is TKN_SOURCE_INVALID and nothing is fetched

  Scenario: Error path — a repository made to list without end
    Given a repository whose folders name one another ten times over at forty levels
    When it is read
    Then the read ends at the limit and the source is unreachable

  Scenario: Error path — a source that never answers
    Given a host that accepts the connection and sends nothing
    When its source is read
    Then the read is given up and the source is unreachable

  Scenario: Error path — a team at its limit of sources
    Given a team with 50 sources
    When an owner adds another
    Then the answer is TKN_SOURCES_TOO_MANY

  Scenario: Happy path — a desktop asks its team server
    Given a desktop paired with a team server that has knowledge on
    When a recall asks beyond the workspace
    Then the team's results are in the answer or follow as More found

  Scenario: Edge case — the function is switched off
    Given a team server whose knowledge function was switched off after the desktop connected
    When a recall asks beyond the workspace
    Then the team is named neither as answered nor as unanswered
```

**Gaps:** None.
