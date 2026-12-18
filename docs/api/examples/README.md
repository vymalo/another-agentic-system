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

Next: [A person's prompt library](README-2.md).
