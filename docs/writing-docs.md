# Writing docs

A change updates its docs in the same pull request.

## Rules

- **Keep pages short.** Lead with what the reader needs. Put the rest in an `::: in-depth` block. A page is at most
  2,400 words, a ten-minute read: `tools/docs-check` fails on a longer one.
- **A decision is an ADR.** The owner adds it, with the next number, to a private context repository. Add its
  number and title to [arc42 section 9](architecture/09-architecture-decisions.md). Change a past decision with a dated amendment or a superseding ADR, never by
  rewriting it. See the [ADR index](architecture/09-architecture-decisions.md).
- **A process is a Mermaid pair**, then prose: a `sequenceDiagram` for the interaction and a `stateDiagram-v2` for the
  lifecycle.
- **Mark facts** as *verified*, with the date and the source, or as *unverified*.
- **Screenshots are the web's own.** `pnpm screens`, run in `web/`, writes them to `web/e2e/__screens__/`. Link those
  files and never copy them. Use a `<picture>` of the light and the dark file, with alt text that says what the screen
  shows. Add a caption that says it comes from the web's mock server.
- **Open questions are never deleted.** They move between Open, Closed and Moved on the
  open-questions page, which the owner keeps in a private context repository.
- **A page for people carries no line of a file.** Name the file or the crate. The line number, the test that proves
  a case and the commit a claim was checked at belong to [the two trees](#two-trees-docs-for-people-and-docs-for-agents).

The gate is `tools/docs-check`. Every diagram parses, and every relative link and image resolves. No committed merge
conflict (`<<<<<<<`, `=======`, `>>>>>>>`) is left in a Markdown file. Its commands are in
[CONTRIBUTING.md](../CONTRIBUTING.md#set-up-build-and-test).

## Run the site

Run these from the root of the repository.

```sh [terminal]
npm --prefix docs ci
npm --prefix docs run dev
```

Before you open a pull request, build the site and check its links.

```sh [terminal]
npm --prefix docs run build
npm --prefix docs run check:links
```

## Two trees: docs for people and docs for agents

There are two kinds of reader, and they want opposite things. A person wants the answer first. An agent that will
change the code wants the procedure, the invariants to check and the evidence. The evidence is the file and the line,
the test, the commit. The two trees keep them apart ([ADR 0113](architecture/09-architecture-decisions.md),
which follows adam-rs ADR 0079).

| Tree | Reader | Holds |
|---|---|---|
| `docs/` | people; this is what the site publishes | the answer, tables, Mermaid pairs, file names — no line numbers, no test-by-test proof |
| `.agents/docs/` | agents; never published, never in the sidebar | the procedure, the invariants to check, the evidence, how to run the gates |

- **A pair shares its relative path.** The agents' half of a page sits at the same path under `.agents/docs/`. The
  two link each other: the page for people points at the evidence, and the agents' page opens with a link back.
- **A file with no page for people** (the scenarios' assertions, the invariants) sits at the top of `.agents/docs/`.
  The check names it as agents' only, so adding one is a decision, not a default.
- **The ADRs and a dated vendor review keep their evidence as written**: they are records of what was true when they
  were written.
- **`tools/docs-check` holds the rule.** It fails on a line number in a page for people, and on a pair that links one way.
  It also fails on a page named as still mixed that no longer carries one, so that list can only shrink.

## Where a page goes

[STRUCTURE.md](../docs/.vitepress/STRUCTURE.md) decides the sections and groups of the site, how a page is written,
how long a sidebar label may be, and how links work.
