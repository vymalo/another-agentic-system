---
sidebarTitle: "Architecture"
---

# Architecture

The architecture of another-agentic-system, in arc42: one page per section, each in one mode. A section with nothing true to say has no page.

| arc42 section | Page | What it holds |
|---|---|---|
| 1 Introduction and goals | [01-introduction-and-goals.md](architecture/01-introduction-and-goals.md) | The goal and the principles |
| 3 Context and scope | [03-context-and-scope.md](architecture/03-context-and-scope.md) | The neighbours, what crosses the boundary, the agent hosts |
| 5 Building block view | [05-building-block-view.md](architecture/05-building-block-view.md) | The components and containers; the orchestrator's 48 crates in [core and edge](architecture/05-orchestrator-crates.md) and [adapters](architecture/05-orchestrator-adapters.md); its behaviour in [How the orchestrator works](orchestrator.md) |
| 6 Runtime view | [06-runtime-view.md](architecture/06-runtime-view.md) | How a job flows, and its lifecycle |
| 7 Deployment view | [07-deployment-view.md](architecture/07-deployment-view.md) | Where it runs |
| 9 Architecture decisions | [09-architecture-decisions.md](architecture/09-architecture-decisions.md) | The ADRs by number and title |
| 12 Glossary | [Concepts](concepts.md) | The words the documentation uses |

Most of the text moved from the earlier pages on 2026-12-03 and has not been checked against the code since. The crate pages and rows marked *verified 2026-12-09* were checked at commit 303d1e7e.
