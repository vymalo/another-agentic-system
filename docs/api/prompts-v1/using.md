# Prompts: using the library

Part of [prompts (v1)](../prompts-v1.md).

![A person fills in and renders a prompt](recipe.svg)

MUST, SHOULD and MAY are as in RFC 2119. Vectors: [`examples/prompts/`](../examples/prompts/). **Using a prompt** (any person):

1. If `getConfig` has no `prompts`, offer no library.
2. `listPrompts` (`scope=all`, the default) gives summaries: `name`, `title`, `description`, `variableCount`, `own`. Sort by `name` yourself: the server orders by `id`. Page with `nextCursor`.
3. `getPrompt` for the chosen one: `body`, `variables` (questions of the UI catalog) and `revision`.
4. Draw `variables` as a [`Choices`](../ui-catalog-v1.md) form with the client's own catalog renderer; the answer is the catalog's (`answers`, one entry per variable, in order). A client that cannot draw a kind of question does not offer the prompt. With no variables send `answers: []`.
5. `renderPrompt` with the `answers` and the step 3 `revision` (409 `stale_revision`: read again). The `text` goes into the message box; the person edits and sends it as an ordinary message.
6. A client draws `title`, `description` and `body` as plain text, never the author's Markdown or HTML, and runs nothing in them.

**Owning prompts:** `createPrompt`; `updatePrompt` with the `revision` last read (409 `stale_revision`: read again and redo); `deletePrompt`.

Offer the sharing control only when `getMe` lists `prompts.share`. A prompt shared before the person lost it stays shared and frozen: only the edit that empties `audience` and the delete are accepted, any other edit is 403 `forbidden`. Offer "stop sharing" beside the edit.

![The sharing states of a prompt](lifecycle.svg)

