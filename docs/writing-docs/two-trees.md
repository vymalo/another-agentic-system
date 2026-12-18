---
sidebarTitle: "Two trees: people and agents"
---

# Two trees: docs for people and docs for agents

Part of [Writing docs](../writing-docs.md). A person wants the answer first. An agent that will change the code wants the procedure, the invariants and the evidence (file and line, test, commit). Two trees keep them apart (ADR 0113, after adam-rs ADR 0079):

| Tree | Reader | Holds |
|---|---|---|
| `docs/` | people; published | the answer, tables, figures, file names; no line numbers or test-by-test proof |
| `.agents/docs/` | agents; never published or in the sidebar | procedure, invariants to check, evidence, how to run the gates |

- **A pair shares its relative path.** The two halves link each other: the page for people points at the evidence, the agents' page opens with a link back.
- **A file with no page for people** (the scenarios' assertions, the invariants) sits at the top of `.agents/docs/`. The check names it as agents' only, so adding one is a decision.
- **ADRs and a dated vendor review keep their evidence as written.**
- **`tools/docs-check` holds the rule:** it fails on a line number in a page for people, and on a pair that links one way. It also fails on a page named as still mixed that no longer is, so that list only shrinks.
