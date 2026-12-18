# Golden event transcripts: A person's prompt library

Part 2 of [Golden event transcripts](README.md).

## A person's prompt library

[`prompts/`](prompts/) holds the conformance vectors of [`../prompts-v1.md`](../prompts-v1.md): `references.json` (a body to its segments or its
error), `prompts.json` (a whole save), `render.json` (a prompt, an answer and the text, or the refusal) and `requests.json` (raw requests and the
status and `code` of each). `orch_core::prompt` and `orch-api`'s tests read them in Rust, `web/mock/prompts.test.ts` is the web's run of them. A string
written as `{"$concat": [piece, ...]}` is the pieces joined (a piece is a string or `{"$repeat": text, "times": n}`): a reader expands it first.

## More of this page

These sections are on pages of their own:

- [The event transcripts](pages/the-event-transcripts.md#the-event-transcripts)
- [The event transcripts (continued)](pages/the-event-transcripts-continued.md)
- [AG-UI streams](pages/ag-ui-streams.md#ag-ui-streams)
- [Connect streams](pages/connect-streams.md)
