# Writing docs

A change updates its docs in the same pull request.

## Rules

- **Keep pages short:** at most 400 tokens (characters divided by 4, links and code included). Split the rest into a folder beside the page, which becomes an index of its parts. A figure is a small SVG file next to the page, not Mermaid.
- **A decision is an ADR.** The owner adds it, with the next number, to a private context repository. Add its number and title to [arc42 section 9](architecture/09-architecture-decisions.md). Change a past decision with a dated amendment or a superseding ADR, never by rewriting it.
- **Mark facts** as *verified* (date, source) or *unverified*.
- **Screenshots are the web's own.** `pnpm screens` in `web/` writes them to `web/e2e/__screens__/`. Link those files, never copy them. Use a `<picture>` of the light and dark file, with alt text saying what the screen shows. Add a caption that it comes from the web's mock server.
- **Open questions are never deleted.** They move between Open, Closed and Moved on the open-questions page in a private context repository.
- **No line of a file in a page for people.** Evidence belongs in [the agents' tree](writing-docs/two-trees.md).

The gate is `tools/docs-check`: diagrams parse, relative links and images resolve, no merge-conflict marker is left. Commands: [CONTRIBUTING.md](../CONTRIBUTING.md).

## More

- [Run the site](writing-docs/run-the-site.md)
- [Two trees: docs for people and for agents](writing-docs/two-trees.md)
- Sections, groups, sidebar labels and links: [STRUCTURE.md](../docs/.vitepress/STRUCTURE.md).
