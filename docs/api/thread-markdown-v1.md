# Thread as Markdown (v1)

- **Status:** contract written 2026-11-14 ([ADR 0067](../architecture/09-architecture-decisions.md), wave 1, slice 6). It describes what the web writes; *unverified* by a second client.
- **Covers:** how one thread becomes one `.md` file, so a second client writes the **same file**. The input is the [`exportThread`](../../orchestrator/schema/chat.cstack) document (`ThreadExport`) and nothing else.
- **Vectors:** [`examples/thread-markdown/`](examples/thread-markdown/): each `<name>.export.json` is an input and `<name>.md` the file a client MUST write, byte for byte. `web/mock/thread-markdown.test.ts` holds the web to them.

The file is for **people**. A program that needs the log uses the JSON. Nothing in the Markdown is absent from the JSON export; a step's input and output are left out on purpose.

## Parts

- [The shape of the file](thread-markdown-v1/shape.md)
- [The one rule: a message is a block quote](thread-markdown-v1/quote-rule.md)
- [Rules](thread-markdown-v1/rules.md#rules)
- [What is not escaped, and why](thread-markdown-v1/rules.md#what-is-not-escaped-and-why)
- [Limitations (API gaps)](thread-markdown-v1/rules.md#limitations-api-gaps)
- [Client recipe for Copy and Quote](thread-markdown-v1/rules.md#client-recipe-for-copy-and-quote)
