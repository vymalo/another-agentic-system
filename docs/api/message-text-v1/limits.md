# Message text (v1): limits, streaming, copy

Part of [Message text (v1)](../message-text-v1.md).

## Size limits

Highlighting and typesetting run on the thread that draws the screen, so above these sizes a client SHOULD show plain text:

| What | Plain text above | Why |
|---|---|---|
| A formula | 5,000 characters, as a code block | Typesetting 50,000 took 1.9 s and 4 MB of tree in the web |
| A fenced code block | 20,000 characters or 500 lines | Colouring 200,000 characters took 1.3 s in the web |

These are the web's numbers. Another client MAY choose its own, and SHOULD say which.

## Streaming

While text arrives, a client SHOULD NOT colour code: the block grows on every piece and the colours flicker. It colours the block once, when the text is final. An unclosed `$$` is text.

## Copy and quote

A client copies and quotes the **source text** (the Markdown), never the drawn page.

- Copy puts it on the clipboard as `text/plain` only, and says in words when the clipboard refuses.
- Quote puts the text, or the selected part, into the composer as a block quote the person edits.

The full rules are in [`thread-markdown-v1.md`](../thread-markdown-v1/rules.md#client-recipe-for-copy-and-quote). The web's code and tests are in [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#code-and-math-in-answers).
