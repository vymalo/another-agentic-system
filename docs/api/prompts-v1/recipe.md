# Prompt library (v1): the recipe

Part of [A person's prompt library (v1)](../prompts-v1.md).

![Using a prompt](recipe.svg)

**Using a prompt** (any person):

1. If `getConfig` has no `prompts`, offer no library.
2. `listPrompts` (`scope=all`, the default) gives summaries: `name`, `title`, `description`, `variableCount`, `own`. Sort by `name` yourself (the server orders by `id`) and page with `nextCursor`.
3. `getPrompt` gives `body`, `variables` (UI catalog questions) and `revision`.
4. Draw `variables` as a [`Choices`](../ui-catalog-v1.md) form **with the client's own catalog renderer**; the answers are the catalog's (`answers`, one per variable, in order). **A client that cannot draw a kind of question does not offer the prompt.** With no variables send `answers: []`.
5. `renderPrompt` with the `answers` and the step-3 `revision` (`409 stale_revision`: read again). The `text` goes into the message box for the person to edit and send as an **ordinary message**. Nothing here sends it.
6. **Shared text is text.** Draw `title`, `description` and `body` as plain text, never the author's Markdown or HTML, and run nothing in it.

Owning, sharing and the life of a prompt: [owning and sharing](sharing.md).
