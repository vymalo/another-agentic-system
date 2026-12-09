---
sidebarTitle: "Architecture"
---

# Architecture

This page is the index of the architecture of another-agentic-system.
It follows arc42: one page per section, each in one mode.
The sections with nothing true to say yet have no page.

| arc42 section | Page | What it holds |
|---|---|---|
| 1 Introduction and goals | [01-introduction-and-goals.md](architecture/01-introduction-and-goals.md) | The goal and the principles |
| 3 Context and scope | [03-context-and-scope.md](architecture/03-context-and-scope.md) | The neighbours, what crosses the boundary, the agent hosts |
| 5 Building block view | [05-building-block-view.md](architecture/05-building-block-view.md) | The components and containers; the orchestrator's 48 crates in [core and edge](architecture/05-orchestrator-crates.md) and [adapters](architecture/05-orchestrator-adapters.md); its behaviour in [How the orchestrator works](orchestrator.md) |
| 6 Runtime view | [06-runtime-view.md](architecture/06-runtime-view.md) | How a job flows, and its lifecycle |
| 7 Deployment view | [07-deployment-view.md](architecture/07-deployment-view.md) | Where it runs |
| 9 Architecture decisions | [09-architecture-decisions.md](architecture/09-architecture-decisions.md) | The ADRs by number and title |
| 12 Glossary | [Concepts](concepts.md) | The words the documentation uses |

The text of these pages moved from the earlier architecture and orchestrator pages on 2026-12-03.
Nobody has checked most of it against the code since. The crate pages and the rows marked *verified 2026-12-09* were checked at commit 303d1e7e. The full earlier pages are kept in the owner's private context repository.
