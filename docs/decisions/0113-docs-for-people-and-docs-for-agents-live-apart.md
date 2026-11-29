---
sidebarTitle: "0113 · Docs for people, docs for agents"
---

# ADR 0113 — Docs for people and docs for agents live apart

- **Status:** **proposed (2026-11-28)**, card ANR-1003. It adopts, for this repository, the decision adam-rs took in
  [ADR 0079](https://github.com/vymalo/another-adam-rs/blob/main/docs/decisions/0079-docs-for-people-and-docs-for-agents-live-apart.md)
  (accepted there on 2026-11-26, *verified 2026-11-28* from that file): two trees, one for people and one for agents, at
  the same relative paths. The owner has not accepted this record yet. **Built by the change that brings it:**
  `.agents/docs/` with its first pages, the scenario and invariant detail moved out of `CLAUDE.md`, the links both
  ways, `CLAUDE.md` back to an index of about 150 lines, and the check of decision 6 in `tools/docs-check`.
  The rule is now stated where a person edits a page — [`docs/writing-docs.md`](../writing-docs.md), "Two trees"
  (ANR-1570). **Not built:** the crate `README.md`s keep their file citations. The check reads the source with the fenced blocks blanked and the **inline code kept**, because a citation
  is almost always written in backticks; its first run found one on this tree (`docs/api/extensions.md` cited
  `docs/reference/parity.md:98`) and that line number is gone.

## Context

Two kinds of reader open this repository's Markdown, and they want opposite things from it.

- **People** — someone trying the stack, an operator deploying the chart, a developer embedding the orchestrator, a
  contributor — want the answer first: short sentences, a table, a Mermaid pair, and where the code is.
- **Coding agents** — they change the code and the docs, and must check the change — want the procedure, the
  invariants to verify, the evidence (`path:line`, the test that proves each case, the commit a claim was checked
  at) and the commands that run the gates.

`docs/` is published: `docs-site.yml` builds the VitePress site from it on every push. Whatever is written there is
read by people, and evidence written for a checker is noise to them. The two had mixed in this repository in the two
ways the same split fixed in adam-rs:

- `CLAUDE.md` had grown past an index: one layout row carried the assertion of every scenario script of `dev/`, and
  invariant 3 carried twelve amendments in full. Both are the right material for an agent, and both bury the index
  that agents read first.
- Pages of `docs/` carry `path:line` and test-by-test evidence where they were written from the code:
  `docs/architecture.md`, `docs/open-questions.md`, `docs/vision.md` and two contract pages of `docs/api/`
  (*verified 2026-11-28 at `1f930ae`, the head before this change*: `git grep -cE '\.(rs|ts|toml|sh|sql):[0-9]+' HEAD --
  docs ':!docs/decisions'` names those five; the dated vendor review carries them too and keeps them, by decision 1).

A third fact forces the layout: the site builds from `docs/` only, and the skills CLI reads only
`.agents/skills/*/SKILL.md`. A page outside both is neither published nor installable — which is exactly the place
for evidence.

## Decision

1. **`docs/` is for people, and only for people.** Its pages answer first, in short sentences, tables and Mermaid
   pairs. They may name a file or a crate (where the code is); they never carry a `path:line`, a test-by-test proof,
   a commit a claim was checked at, or a procedure for checking a change. Two kinds of page are dated records and
   keep their evidence as written: the ADRs (`docs/decisions/`) and a dated review of a vendor or a dependency
   (`docs/vendor-check-2026-11-24.md`). The rules a person reads before changing a page are on
   [`docs/writing-docs.md`](../writing-docs.md); stating this one there is the next change.
2. **`.agents/docs/` is for agents.** It holds the procedures, the invariants to check, the evidence and how to run
   the gates. It is not published: the site builds from `docs/` only, and the skills CLI reads only
   `.agents/skills/*/SKILL.md`, so a page here is neither a page of the site nor an installable skill.
3. **A pair shares its relative path.** The agent page of `docs/architecture.md` is `.agents/docs/architecture.md`.
   The page for people links to it, and the agent page opens with a link back. An agent page with no page under `docs/` (the
   invariants, the scenarios) sits at the top of `.agents/docs/`. The `<name>.agent.md` form is not used: `*.agent.md`
   already means a subagent file in an agent folder
   ([ADR 0038](0038-one-agent-definition-linked-into-each-tool.md)).
4. **`CLAUDE.md` is the agents' short index** (`AGENTS.md` stays a link to it): what this is, where things are, the
   rules every change is checked against, the commands, and the table of skills — about 150 lines. Anything longer is
   an agent page it links to.
5. **Skills stay what they are:** instructions other repositories install, vendored from their own repositories and
   pinned in `skills-lock.json` (see *Skills* in `CLAUDE.md`). They are updated with the skills CLI, never by editing
   their files, and they cite either tree by a repository path.
6. **The check holds the split.** `tools/docs-check` is where the rule becomes a gate: it reads the pages of
   `.agents/docs` like any other (diagrams, links), fails on a pair that does not link both ways, and fails on a
   `path:line` in a page for people outside the dated records. An agent page with no counterpart is named in the
   check as agents' only, and a page that still mixes the two is named there too, so both lists can only shrink.

```mermaid
sequenceDiagram
    accTitle: Writing a page for people, with its evidence on the agent page
    participant A as Author
    participant P as Page for people
    participant G as Agent page
    A->>P: answer first, table, diagram, file names
    A->>G: procedure, evidence, path:line, gate
    P->>G: link, same relative path
    G->>P: link back
    A->>P: tools/docs-check: no path:line, pair linked both ways
```

```mermaid
stateDiagram-v2
    accTitle: The lifecycle of a page's evidence
    [*] --> Written
    Written --> Published: a page of docs/ answers
    Written --> Agent: evidence an agent needs
    Published --> Split: evidence moves to .agents/docs
    Agent --> Split: it is the pair of a page
    Split --> Linked: both pages link
    Linked --> [*]
```

## Consequences

- **Text moves, it is never deleted.** What leaves a page for people is on its agent page, and the page for people
  says where. This change moves, into `.agents/docs/scenarios.md`, the assertion of every scenario script of `dev/`
  that `CLAUDE.md` carried, and into `.agents/docs/invariants.md` the twelve amendments of invariant 3 and the
  amendment of invariant 1; `dev/README.md` and `CLAUDE.md` link to them.
- **The paths of the pages for people do not change**, so the site's sidebar, the skills, the crate READMEs and the
  links of the pull request template keep their targets.
- **`CLAUDE.md` gets shorter without losing a fact**: every scenario keeps one line in its family and its name, every
  invariant keeps one or two lines, and the detail is one link away.
- **The check of decision 6 lands with it.** `tools/docs-check` counts the pairs, refuses a pair whose two pages do
  not link each other, and names the pages that still mix the two kinds of text.
- **Still mixed after this change**, and to be split one page at a time (the list the check carries):
  `docs/architecture.md`, `docs/open-questions.md`, `docs/api/signed-turns-v1.md` and `docs/api/locale-v1.md` (their
  `path:line` citations), and the crate `README.md`s, which are written for people who change or embed a crate and keep
  their file citations. The check found one more on the first run — `docs/api/extensions.md` cited
  `docs/reference/parity.md:98` — and that line number is gone rather than the page listed.
- **The list of still-mixed pages can only shrink, and the check says so**: a page named there that no longer carries a
  `path:line` fails until it is removed from the list, so an exemption cannot outlive the reason for it.
- **`docs/writing-docs.md` does not yet say this rule.** Stating it there is the next change.
- **A new agent page is added with its pair link**, and one that answers nothing for a person is named as agents'
  only; the check refuses it otherwise.

## Alternatives rejected

- **Keep the evidence in `CLAUDE.md` and let it grow.** It was the state before: an index of 216 lines whose longest
  line was 19 000 characters of scenario assertions and whose next two were 3 500, which an agent reads in full on
  every session and a person never reads at all.
- **Put the evidence in `docs/`, hidden behind a details block.** The site publishes it anyway, and a reader of the
  site sees a wall of `path:line` in a page written for them.
- **`<name>.agent.md` beside the page for people.** The suffix already means a subagent file in an agent folder, and
  a second meaning for it costs more than a second tree.
