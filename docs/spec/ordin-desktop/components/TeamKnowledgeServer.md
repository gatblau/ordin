# SPEC: Team Knowledge Server

> **Spec set:** `ordin-desktop` · **Phase:** 3 — Component spec · **Status:** Draft (added 2026-12-22, ADR-151, decision 128; supersedes KnowledgeQueryServer.md and KnowledgeReader.md). Not for code generation while G-TKN-1 is open.
> **Mode:** greenfield
> **derivedFromHld:** 0.99.22
> **Crate:** `ordin-team-knowledge-server` · **Build phase:** 8 · **Programs:** T · **Build switch:** `team-knowledge-server`
> **Dependencies:** Team Server, Memory Service (knowledge scope), Knowledge Service, Source Access, Journal, Telemetry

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

The Team Knowledge Server is knowledge on a team server (ADR-151 item 10). It reads the sources an owner lists for a team — Git repositories, Confluence spaces, SharePoint libraries — into the team's memory graph, re-reading a source only when a question needs it and the source has changed since it was last read (**on-demand refresh**). It answers members' questions with a merged, ranked, sourced answer by 1 s and sends **More found** until 5 s, withholds every document the asker could not open at its source, may ask other team servers as proxies, and serves a read-only MCP endpoint to outside tools. It replaces the answering side of ADR-113 (the Knowledge Query Server and Knowledge Reader, never built); the desktop's Knowledge Query Client stays and is pointed at team servers.

## Approach

The question path is the Knowledge Query Server's search over a graph already built, with its deadlines, kept unchanged; what changes is when the graph is built. Instead of the Knowledge Reader's 15-minute duty, each question first asks every in-scope source for its head (latest commit for Git, latest modified time for Confluence and SharePoint) with a 300 ms budget; unchanged sources answer from the graph, changed ones are re-read for their changed documents only, in the background, while the answer by 1 s is sent from the current graph and the refreshed results follow as **More found**. Per-document access is ADR-115's check at the source for the few documents behind the answer. Rejected: *keep the 15-minute duty* (the user chose on-demand refresh, ADR-151 item 10); *re-read whole sources on change* (R-148).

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
5. **Per-document access.** With pairing only, a source added with `readable_by_every_member = false` is refused (`TKN_SOURCE_NEEDS_PER_PERSON`) until company sign-in is configured (A-76). For per-person sources, ADR-115's check at the source for the documents behind the answer; any doubt withholds. *(G-TKN-1: the front door trust design for pairing-signed members is redone against ADR-115 before this function is switched on.)*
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

  Scenario: Error path — a document the member cannot open is withheld
    Given a per-person source and a document the member could not open at its source
    Then the document is absent from that member's answers

  Scenario: Error path — pairing-only team adds a per-person source
    When the owner adds a source with readable_by_every_member false and no company sign-in
    Then the answer is TKN_SOURCE_NEEDS_PER_PERSON
```

## Performance / Security / Observability

- **Performance:** first answer by 1 s, **More found** until 5 s (07); head checks within 300 ms per source; no model call and no full re-read on a question's path.
- **Security:** pairing-signed members only, checked per call; per-document access as ADR-115; content is data, never instructions; read-only toward sources.
- **Observability:** metrics `team_knowledge_head_checks_total{outcome}`, `team_knowledge_documents_read_total`, `team_knowledge_answer_seconds`; log fields `team_id`, `source_id`, `changed_documents`; spans `knowledge.head_check`, `knowledge.refresh`, `knowledge.answer`.

## Gaps

- **G-TKN-1 (Unconfirmed assumption):** the front door trust condition for pairing-signed members (C-117) is not yet redone against ADR-115. Until it is closed by a design pass and recorded here, this spec stays Draft and `team-knowledge-server` stays off.
