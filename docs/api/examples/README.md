# Golden event transcripts

What the real orchestrator emits, one file per scripted agent behaviour. They pin the *meaning*
of the events (kinds, `agent_status` spellings, failure shape, message finality), which
[`chat.cstack`](../../../orchestrator/schema/chat.cstack) cannot: `EventData` is an untyped bag there. (No operation returns
these events any more: the legacy `listEvents` and `streamEvents` were removed on 2026-09-30. They are
the log itself, which the AG-UI streams below project.)

## Thread as Markdown

[`thread-markdown/`](thread-markdown/) holds the conformance vectors of [`../thread-markdown-v1.md`](../thread-markdown-v1.md): each
`<name>.export.json` is an export (`exportThread`) and `<name>.md` the file a client must write from it, byte for byte. A client in
another language reads the pairs and compares; `web/mock/thread-markdown.test.ts` is the web's run of them.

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
