# Agentic Memory (`recall`) — High-Level Design

> **Mode:** draft
> **Generated from:** inline context — three source notes, not kept in this repository
> **Revision:** 0.14.0
> **Last updated:** 2026-12-19

## Orientation

> **Revision 0.14.0 (ADR-023, 2026-12-19):** `memory` is now a library that ordin embeds. The
> standalone service described below — its HTTP and MCP edges, OIDC validation, container and
> embedded SurrealDB store — has been removed; storage is SQLite or PostgreSQL. Sections that
> describe the service are kept as the design history.

This HLD describes `recall`, a standalone memory service for AI agents. It stores facts learned from
interactions and source documents, lets an agent write / recall / forget those facts over an
authenticated HTTP API, keeps them current and consistent over time, and does so under per-user
access control. It is designed to sit behind the agentic-search broker — an agent's sandboxed
script calls `recall` through the broker, which injects an OIDC-issued identity. The design is
forward-looking (greenfield); `memory` does not yet exist in code. The next move is `/spec` against
this folder to produce the Low-Level Design. Revision 0.13.0 (ADR-022) makes a fact one subject–predicate–object triple whose object may be a value, records conflicts between sources instead of resolving them, and removes an entity with its last fact. Revision 0.12.0 (ADR-021) completes the graph: a fact carries the entities and links the agent
states, recall matches the entities a query names and follows live links one hop as a further ranked
list, a source's trust enters the final score, consolidation stays the caller's, and each fact says
whether it is fading.

## Contents

- [00 — Overview](./00-overview.md) — Summary, Motivation, Goals, Non-goals, Glossary.
- [01 — Context](./01-context.md) — System context diagram, external actors, neighbouring systems.
- [02 — Architecture](./02-architecture.md) — System architecture diagram, component responsibilities.
- [03 — Sequences](./03-sequences.md) — Principal sequence diagrams (recall, remember, consolidate, forget).
- [04 — Domain](./04-domain.md) — Domain Model, Data Lifecycle.
- [05 — Tech stack](./05-tech-stack.md) — Tech choices and rationale.
- [06 — Regulatory](./06-regulatory.md) — Compliance obligations and how the design addresses them.
- [07 — Cross-cutting](./07-cross-cutting.md) — Cross-cutting Concerns table, NFRs.
- [08 — Interfaces](./08-interfaces.md) — External interfaces (names and shapes only).
- [09 — Decisions](./09-decisions.md) — Architectural Decision Records (ADRs).
- [10 — Risks](./10-risks.md) — Risks, Alternatives, Dependencies, Rollout/Rollback.
- [99 — Changelog](./99-changelog.md) — HLD revision history.
