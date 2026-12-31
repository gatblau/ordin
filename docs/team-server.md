# The team server, in plain language

**One small server a team runs for itself, holding everything the team shares: its workspace, its memory, its knowledge and its architecture register.**

> **Deprecated: the team server is to be removed.** A team now shares its workspaces, memory and architecture register through a Git repository, with no server: see [Team knowledge](features/team-knowledge.md) and [Architecture register](features/architecture-register.md). The ordin desktop app you download does not offer the team server. This page is kept to describe the code that is still in the repository.

Status: Deprecated. Its code can still be built from this repository. Nothing new is added. Team knowledge (sections 8 to 10) is switched off.

---

## 1. Why a team server?

A team works best when everyone, people and agents alike, works from the same picture: the same workspace, the same remembered facts, the same knowledge and the same view of the systems it builds and runs. Each person's Ordin runs on their own desktop, so something has to hold that shared picture and keep it true while many people change it at once. That takes a program that is always running, which can:

- **Keep shared data consistent.** Apply a bundle of related changes all or nothing, refuse a change built on an out-of-date copy, and show exactly which items and fields conflict so a person can settle them. Structured data such as an architecture register cannot be trusted without this.
- **Tell everyone at once.** Send each change to every member the moment it happens, so nobody works from a stale copy.
- **Answer questions on the team's behalf.** At the moment someone asks, check whether each source has changed, and ask the source system whether *that person* may open each document, before showing anything.
- **Keep the record.** Hold every earlier version and who changed what, so nothing the team knew is silently lost.
- **Know who belongs.** Decide who may read, share or publish, team by team.

The team server does all of this with **one** server, **one** sign-in, **one** membership list and **one** way of sharing changes, so each shared function does not need a server of its own.

**What a team gets today:** a shared workspace, shared memory and shared knowledge pages that reach every member the moment they change; agentic search, where each agent recalls from the team's memory as well as the person's own; and a shared architecture register. **Next:** team knowledge, where the server answers questions from the team's sources (sections 8 to 10), once its trust check is redone.

```mermaid
flowchart LR
    subgraph Team["One team"]
        A[Ana's desktop]
        B[Ben's desktop]
        C[Chen's desktop]
    end
    A <--> TS[(Team server)]
    B <--> TS
    C <--> TS
    TS --- W[Shared workspace]
    TS --- M[Shared memory]
    TS --- K[Team knowledge]
    TS --- R[Architecture register]
```

## 2. What it is

The team server is the Ordin server started in its **team profile**. Every profile can be reached remotely: a desktop acts as the screen for a server running elsewhere, talking to it over HTTPS (the Remote API) and receiving live updates. Remote access is therefore not a profile of its own; profiles differ in what they hold and who may connect.

| Profile | Who it serves | What it holds | How a desktop connects |
|---|---|---|---|
| Personal | One person | That person's own work, running while their laptop is closed | The owner pairs their own desktop |
| Agent | Callers of a hosted agent | Hosted agents only | Single sign-on with the organisation's account, admitted by role; pairing is refused |
| **Team** | The members of one or more teams | Each team's shared workspace, memory, knowledge and register | Each member pairs their desktop and holds a role in each team |

- **The team runs it.** It installs with no administrator rights and needs no organisation identity system.
- **It does not run agents.** Agents run on each person's desktop (or on an agent-profile server). The team server only keeps and serves shared state.
- **It keeps its data in PostgreSQL**, with a separate area for each of its four functions.
- **Each function is switched on separately**, so a team can start with the shared workspace and add the rest later.
- **One server can host several teams.** Every record carries its team, and no team can read or write another team's data.

## 3. Joining and roles

A member joins by **pairing** their desktop, using the pairing line the server's setup command prints. The server keeps only a hash of each desktop's key; the desktop keeps its key in the computer's secure keychain. Single sign-on may be added later as an option; it is never required.

| Role (per team) | May |
|---|---|
| Owner | Everything a member may, plus invite, remove and change roles |
| Member | Read, share and publish |
| Reader | Read only; an attempt to publish is refused |

> A desktop key identifies a **computer**, not a person. The name on a change is the name the desktop gives, so the record of who did what is only as trustworthy as the desktops the team pairs.

## 4. How sharing works

Every function shares the same way:

1. A desktop sends a **change set**: a bundle of changes meant to go together.
2. The server applies all of it or none of it, and gives the team a new **team revision** number (for example, 1,204).
3. Every connected desktop is told about the new revision at once over a live feed.
4. A desktop that was offline asks for everything since the last revision it saw.

```mermaid
sequenceDiagram
    participant A as Ana's desktop
    participant S as Team server
    participant B as Ben's desktop
    A->>S: Change set (all or nothing)
    S->>S: Apply, record team revision 1,204
    S-->>A: Accepted, revision 1,204
    S-->>B: Live feed: revision 1,204 is available
    B->>S: Fetch changes since 1,203
    S-->>B: Changes for 1,204
```

**When two people change the same thing:**

- **Workspace items, memory facts and knowledge pages:** the later share wins. The replaced version is kept as an earlier version and the change shows in *Team activity*, so nothing is silently lost.
- **Architecture register:** the server refuses a change based on an out-of-date copy and lists the conflicts. A person decides, field by field. Architecture data is never merged silently.

**Team activity** records, for every revision, the sending desktop, the person's name, any agent involved and the time. Earlier versions and Team activity are kept for 400 days; the newest version of every item is never removed. Backups aim to lose at most 24 hours of changes, and a restore test is part of the release check.

## 5. Git folder or team server, side by side

The desktop does not care which carrier a team workspace uses: the screens, the consent card and the sync controls are the same.

```mermaid
flowchart TB
    D[Desktop sync and screens] --> I{Team carrier}
    I --> G[Git team folder<br/>fetches on a timer]
    I --> T[Team server<br/>live feed]
```

- One desktop can hold Git-carried and server-carried workspaces at the same time.
- An owner moves a workspace with **Move to team server…** or **Move to repository…**. The old copy is left untouched and marked "moved".
- A workspace on the team server keeps no Git mirror.

---

## 6. Memory and knowledge pages: what is the difference?

**Memory is a knowledge graph**; the two names mean the same store. One memory serves the desktop, the personal server and the team server. They differ only in where it is kept and in each fact's *scope*: a workspace, or a separate knowledge area. Beside memory sit **knowledge pages and source documents**: the explanations people read.

| | Memory (the knowledge graph) | Knowledge pages and sources |
|---|---|---|
| **Holds** | Short **facts**, the **things** they are about and the **links** between them: "Borealis supplies packaging" | **Pages and documents**: longer explanations, each showing where its points came from |
| **Comes from** | Agents keep what is worth remembering as work happens: preferences, decisions, what they learned | Ordin writes or updates a page when work finishes; people write and edit pages; source documents are read from the team's repositories |
| **For** | Recall, so an agent does not ask the same thing twice | Explanation, so an agent or person can read the full picture and check the source |
| **Changes by** | A fact that stops being true is closed, not erased; unused facts fade | A page is edited and versioned, and marked when one of its sources changes |
| **Uses AI itself?** | No. Agents do the reading; memory keeps the facts in order | Ordin's agents write the pages |

Facts are drawn **from** pages and documents: each fact remembers the page and section it came from, and a fact backed by a knowledge page ranks above the same fact from a plain document.

```mermaid
flowchart LR
    K[Knowledge pages<br/>and source documents] -- facts are drawn from --> M[Memory = knowledge graph<br/>facts, things, links]
    M -- each fact points back to its source --> K
    M --> A[Agent recall]
    K --> R[Reading the full explanation]
```

On the team server both get a shared tier:

- **Team memory** holds the facts members share, each belonging to the team workspace it was shared from, exactly as with the Git folder but reaching everyone at once. When an agent recalls something in a team workspace, Ordin searches the person's local memory first, then the team's, and ranks the answers together. Each team fact says who shared it and when.
- **Team knowledge** reads the team's pages and documents into its own knowledge area and answers questions as the team's front door (section 8).

This is **agentic search**: an agent, while working, decides for itself when it needs to know something, looks it up and uses the answer, without the person typing a search. It gets facts it can act on, each naming its source, and the person can always see **What Ordin used**: which agent and which source each answer came from.

## 7. The architecture register

The register is the team's inventory of its enterprise landscape: applications, IT components, business capabilities, processes, data, interfaces, providers, initiatives, objectives and platforms, and how they relate. It is Ordin's own, so there is no external licence and the team owns its copy.

**Two tiers.** Each desktop has a **local draft** that works with no server. The team server holds the **shared, published register**. A person edits the draft and **publishes** a chosen set of changes; **pull** brings in everyone else's work without ever discarding a local edit.

```mermaid
flowchart LR
    subgraph Desktop
        D[Local draft register]
    end
    subgraph Server["Team server"]
        S[Shared register]
    end
    D -- Publish a change set --> S
    S -- Pull --> D
    S -. Refuses a stale base,<br/>lists the conflicts .-> D
```

**Agents help, people decide.** Agents use one register tool. Per workspace, an agent may do nothing, read, edit the local draft, or also ask to publish. Nothing is published until the person approves a card showing the exact changes.

**Views**, built in with no set-up:

| View | Answers |
|---|---|
| Technology radar | Which technologies do we adopt, trial, assess or hold? |
| Roadmap | When do our initiatives and objectives start and end? |
| Capability maturity | How mature is each capability, and how far from target (L0 to L5)? |
| Critical dependency map | If this fails or is replaced, what else is affected? |
| Duplication heat map | Which capabilities are supported by too many applications? |
| Application portfolio | Which applications do we invest in, migrate, tolerate or eliminate, judged by business fit and technical fit? |

Reports cover inventory, completeness, the landscape, recent changes and upcoming end-of-life dates. A matrix sets any two kinds of element against each other, such as applications against capabilities, showing in each cell how they are related or a chosen value. Every figure drills down to the elements behind it, and every view says which tier and revision it shows. Because every change is versioned, a past edition of the radar or an old maturity score can be read back.

**Bringing data in.** Connectors to other tools exchange data with the **local draft** only, never the shared register. A connector's proposed deletion removes nothing until the person confirms, and every value remembers where it last came from.

---

## 8. Team knowledge: the server as a knowledge agent

With its knowledge function on, the team server is the team's **knowledge agent**: the one front door the team's Ordins ask. A person never needs to know which source, or which other team, holds the answer.

**What it reads.** The owners list its sources: Git repositories (GitHub or GitLab), Confluence spaces and SharePoint libraries, Markdown and text files for now, Word and PDF later. Jira is not a knowledge source in the current design. Each fact it keeps remembers the document and version it came from.

It may also have a list of **other knowledge agents** to ask, such as another team's or a department's server. Each publishes a short **table of contents**: what it reads and the main things it knows about. See [the knowledge fabric](knowledge-fabric.md) for how these front doors connect into a wider network.

### When a question arrives

```mermaid
sequenceDiagram
    participant O as Person's Ordin
    participant TS as Team server (front door)
    participant Src as Team's sources
    participant KA as Other knowledge agents
    O->>O: Search own memory first
    O->>TS: The question only, as this person
    TS->>TS: Recent answer still valid? Return it at once
    TS->>Src: Has any source changed? Re-read only those
    TS->>TS: Search own knowledge graph
    par asked at the same time, with a deadline
        TS->>KA: Question, to the two or three whose contents fit
    end
    KA-->>TS: Best facts, each with its source
    TS->>TS: Check the person may open each source, merge best first
    TS->>TS: Keep the result for the next person who asks
    TS-->>O: One ranked, sourced result, aiming for about 1 second
    TS-->>O: "More found" for anything up to 5 seconds
    O->>O: Write the reply, show What Ordin used
```

1. **Ask locally first.** The person's Ordin answers from its own memory. Only if it is not confident does it send the question, and nothing else, to the server. The conversation never leaves the computer.
2. **Reuse a recent answer** if the same question was answered recently and none of its sources have changed.
3. **Refresh only what changed.** The server checks its sources at that moment and re-reads only changed documents. Nothing is re-read on a timer.
4. **Search, then ask others in parallel.** If its own graph is not enough, it asks only the other agents whose tables of contents fit, all at once, and waits about a second.
5. **Check, merge, rank.** For every fact, it asks the source system whether *this person* may open that document, and drops anything they may not. Nothing about a restricted document is revealed before the check passes. Facts backed by a page a person checked come first.
6. **Reply** within about a second; anything arriving up to five seconds later is added as **More found**, and the answer names sources that did not reply. The search uses no AI, so it is fast and predictable and the server needs no model. The person's Ordin uses AI once, to write the answer, and shows each fact, its source and version under **What Ordin used**.

### How answers are kept

| What | Where | How long |
|---|---|---|
| The **result** of a recent question | Saved results, labelled with the versions of the sources used | Until any of those sources changes; then dropped at once |
| **Facts** from sources and other agents | The knowledge graph, each with source and version | Searchable; fade if unused; closed, not erased, when no longer true |
| **Popular knowledge** from another agent | If the front door keeps asking another agent about one repository, it starts reading that repository itself | For as long as it reads it |

Saved results are filtered per person: someone asking later sees only what they may open.

The knowledge agent writes **no knowledge pages** on its own, so trusted knowledge is never machine-made without a person approving it. A good answer becomes lasting team knowledge when a person's Ordin writes it up as a page and the person **shares it to the team server**, where it ranks first. In future, where many facts exist and no page does, the agent may **suggest** a page as a change the team approves.

**Who else can ask.** Anything that speaks MCP, such as another team's agent or a developer's coding tool, can ask under the same rules: it signs in, sees only what it may read, and can only search, never change. Owners can turn this route off.

**Why inside the team server?** Ordin's earlier design ran each team's knowledge agent as its own agent-profile server, re-reading its sources every 15 minutes. Inside the team server it shares the pairing, roles and membership list of everything else, and re-reads a source only when a question finds it changed.

## 9. Why not just search Confluence, SharePoint and Git directly?

An agent can already search each system through its own connector, signed in as you. With a few sources and the odd question, that works. The difference shows when a team does it every day.

| | Searching each system per question | A knowledge base on the team server |
|---|---|---|
| **What comes back** | Whole matching documents; the model reads them all, every time, within a limited context | Facts and checked pages with source and version; the reading was done once |
| **Speed** | Many seconds and several model calls: pick systems, search each, read, reason | About a second; no AI and no downloading while you wait |
| **Where to look** | The agent guesses among many spaces, sites and repositories | Already gathered in one place, filed by the things it is about |
| **Joining the dots** | A question needing a wiki page, a design document and a contract returns three separate lists | Facts from all sources are linked through the things they share |
| **Same thing, different names** | "BRL", "Borealis" and "Borealis Ltd" look like three suppliers | A glossary files them under one name |
| **What the team learned** | Lost when the conversation ends | Kept as facts and pages everyone reuses |
| **What people trust** | Every result counts the same, checked, stale or abandoned | Checked pages first; out-of-date ones marked; deprecated ones last |

Those systems stay where documents live and where access is decided: knowledge is shown only to someone who could open the source. The team server adds **knowledge that has already been read, linked, checked and shared**.

## 10. Building a knowledge base for building solutions

A team building a solution keeps asking: *What does this system do? Who owns it? What does it depend on? Why did we choose this? What did we agree last time?* The team server lets it grow the answers into a **knowledge base it owns**, as a side effect of doing the work, with a person approving each step that shares it:

```mermaid
flowchart LR
    W[Work in progress<br/>conversations, tasks, reviews] --> F[Fact<br/>kept by an agent]
    F --> P[Knowledge page<br/>Ordin writes it up]
    P --> T[Team knowledge base<br/>on the team server]
    T --> N[Next piece of work<br/>starts from what is known]
    N --> W
```

| Layer | Holds | Example |
|---|---|---|
| Sources | The documents, wiki pages and code where the work lives | A design page, a SharePoint document, a repository |
| Knowledge pages | Explanations people stand behind, citing sources | "How order payments are reconciled" |
| Memory | Short, linked facts agents recall quickly | "The billing service depends on the payments gateway" |
| Glossary | One preferred name per thing, with its other names | "Borealis Ltd", also known as "BRL" |
| Architecture register | Applications, components, capabilities and their dependencies | Which applications support "Invoicing" |

**Even on one desktop** (facts, pages, glossary and local register need no server):

- **New work starts informed**: an agent changing a system already knows its purpose, owners, earlier decisions and known problems.
- **Decisions carry their reasons**: pages record *why*, with sources, so a later change does not undo one by accident.
- **It stays the team's own**: pages are plain Markdown in the Open Knowledge Format, readable by other tools.

**With the team server**, all of it is shared, live, under one membership list, with history:

- **Impact is visible to everyone**: the shared dependency map shows what a change touches, and team knowledge explains each of those things.
- **One person's learning reaches the whole team** at once.
- **Newcomers get up to speed**: a new member pairs and immediately has the team's pages, facts and register, ranked by what people checked.
- **Other tools can use it** through MCP, read-only (section 8).

Searching the source systems answers today's question once. A knowledge base on the team server answers it once **and keeps the answer** for every person and agent who comes next.

---

## Good to know

- **Optional.** Without a team server, today's Git-based sharing is unchanged.
- **Starts small.** The first version ships as a single server.
- **What it costs.** Someone on the team installs it, keeps its PostgreSQL database, takes backups and runs the restore test. Backup and restore need the PostgreSQL 18 client programs (`pg_dump`, `pg_restore` and `psql`) on the server. No administrator is needed.
- **If the server is down**, desktops keep working: register edits stay in each local draft, and every desktop catches up from its last revision when it returns. Git-folder teams are not affected.

## See also

[The knowledge fabric](knowledge-fabric.md) · [Your own server](features/own-server.md) · [Memory](features/memory.md) · [Reports](features/reports.md) · Design: the team server decision (ADR-151) in `docs/design/ordin-desktop/09-decisions.md`
