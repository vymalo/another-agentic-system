# Thread as Markdown (v1)

- **Status:** contract written 2026-11-14 ([ADR 0067](../architecture/09-architecture-decisions.md), wave 1, slice 6). It describes what the web writes; *unverified* by a second client.
- **Covers:** how one thread becomes one `.md` file, so a second client writes the **same file**. The input is the [`exportThread`](../../orchestrator/schema/chat.cstack) document (`ThreadExport`) and nothing else.
- **Vectors:** [`examples/thread-markdown/`](examples/thread-markdown/): each `<name>.export.json` is an input and `<name>.md` the file a client MUST write, byte for byte. `web/mock/thread-markdown.test.ts` holds the web to them.

The file is for **people**. A program that needs the log uses the JSON. Nothing in the Markdown is absent from the JSON export; a step's input and output are left out on purpose.

## Parts

- [The shape of the file](thread-markdown-v1/shape.md)
- [The one rule: a message is a block quote](thread-markdown-v1/quote-rule.md)
- [Rules for the document](thread-markdown-v1/rules.md)
- [Sections and headings](thread-markdown-v1/rules-sections.md)
- [An agent's turn](thread-markdown-v1/rules-turn.md)
- [Files and artifacts](thread-markdown-v1/rules-files.md)
- [Interfaces and form answers](thread-markdown-v1/rules-interfaces.md)
- [Forks, branches and errors](thread-markdown-v1/rules-forks.md)
- [Escaping](thread-markdown-v1/escaping.md)
- [The interface placeholder](thread-markdown-v1/interface-placeholder.md)
- [Limitations](thread-markdown-v1/limitations.md)
- [Client recipe for Copy and Quote](thread-markdown-v1/client-recipe.md)
- [What Quote quotes](thread-markdown-v1/quote.md)
