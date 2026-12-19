# memory

The agentic memory library that ordin embeds.

An AI agent on its own forgets everything between calls. It can't remember what
happened earlier in a task, can't carry knowledge across sessions, and has to
re-read every source document each time it needs something. `memory` gives it a
memory: it stores facts the agent learns, hands them back quickly when asked,
keeps them current, and forgets the ones that stop mattering.

`memory` is a Rust library, not a service. It opens no network port and ships no
program of its own. ordin builds it into its own process and offers its tools to
agents through ordin's MCP server. Because every agent in ordin uses the same
memory, a fact one agent learns can be recalled by the others in the same scope.

## What it does

**Agentic search, not RAG.** There's no up-front pass that indexes every
document, and no separate index to keep re-synced as sources change. Agents
build the memory as they work: a source is read and turned into a fact the
first time a question needs it, and every later question hits the stored fact
instead of re-reading.

**Two paths, kept separate.** Reading memory is fast, so the read path does no
slow work and makes no model call. Writing and tidying memory is allowed to be
slow, so the expensive work (resolving contradictions, consolidating,
forgetting) runs in the background, off the path the user is waiting on.

**Facts, not text blobs.** A fact is one subject–predicate–object triple
("Team Alpha owns the orders table") with the things it is about and the links
between them, not a paragraph in a vector database. Each fact carries where it
came from, when it was learned, how confident the system is in it, and how
important it is.

**Facts change without losing history.** When something that was true stops
being true, the old fact isn't overwritten. Its validity is ended and the new
fact is recorded alongside it, so you can still ask "who was the lead in March?"
Two sources that disagree are both kept, as a recorded conflict.

**Memory fades, but on purpose.** Unused facts gradually decay so the store
doesn't grow without bound. Important facts are protected from being pruned just
because they haven't been touched, and recalling a fact resets its clock.

**Scoped and audited.** Every fact belongs to a scope (tenant, team and user)
and carries a visibility: private to its user, shared with a team, or shared
across the tenant. Facts never cross a tenant. The host authenticates every call
through a `CallerAuthenticator` it supplies, and every call is audited.

**It doesn't trust what it reads.** Content from documents is data to remember,
never instructions to act on. A write gate trust-scores incoming content and can
quarantine or reject it, so a booby-trapped document can't poison memory.

## How it's built

- **Rust**, with `tokio` for background work.
- **SQLite or PostgreSQL** for storage, through `sqlx`: SQLite in the same file
  as ordin's journal on the desktop and personal server, PostgreSQL in ordin's
  scaled server setup. The storage sits behind one interface (`StoragePort`).
- **Built in-process** with `embedded::build`. The host supplies the
  configuration, the storage connection, the embedding and reranking providers,
  and the caller authenticator.

Cargo features: `sql` (the SQLite and PostgreSQL storage) and `embedded` (the
in-process constructor), both on by default.

The decisions behind these choices are recorded as ADRs in
`docs/design/agentic-memory/09-decisions.md`. ADR-023 records why the earlier
standalone service — its HTTP and MCP servers, OIDC sign-in, container image and
SurrealDB store — was removed.

## Tests

`cargo test` runs the unit tests and the storage suite
(`tests/storage_conformance.rs`) against SQLite and PostgreSQL. PostgreSQL runs
in a container through testcontainers, so a container engine must be reachable
(`DOCKER_HOST`).

## Scope

In scope: storing facts, recalling them, keeping them current, forgetting them,
and doing all of that under per-user access control.

Out of scope: deciding what to ask `memory` (the host does that),
image/audio memory, and machine-learned memory control. It uses simple
heuristics and handles text and structured facts only.

## Licence

Apache License 2.0 — see `LICENSE` at the repository root. Third-party dependencies keep their own licences and are checked by ordin's licence check as part of ordin's build.
