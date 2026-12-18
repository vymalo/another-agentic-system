# Golden event transcripts: AG-UI streams, part 11

Part 11 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `stream.agui.json` golden is the live text a viewer reads ([`../agui.md`](../../agui/the-agent-s-words.md#live-text), ADR 0027): the reply `msg-3` is
opened by its first piece (`TEXT_MESSAGE_START` with `metadata["vymalo.live"]`), grows by two more (`CONTENT` with the `offset`, in UTF-16
code units, of what was said before), and is completed by the log's message: `CONTENT ""` with `{offset: 18, final: true}` and `END`
with `{final: true}` and the `id: 3`, while the status that repeats the words says no more. None of the live frames has an `id:`.
The reference client's `expected/stream.json` shows one message, `msg-3`, with the whole text.

Next: [part 12](ag-ui-streams-12.md).
