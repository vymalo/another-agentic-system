# Golden event transcripts: AG-UI streams, part 5

Part 5 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `catalog.agui.json`, `run-catalog.agui.json` and `connect-catalog.agui.json` goldens are the UI catalog a viewer and a requester read
([`../agui.md`](../../agui/locale.md#the-ui-catalog), ADR 0023): the `ui_catalog` event has **no frame**, so each run is an ordinary run, and the only trace
is `thread.uiCatalog` (`{catalogId, version, digest}`) in every `STATE_SNAPSHOT`: version 1 in the first job, version 2 from the second job on, and
still version 2 in the third, whose version-1 catalog was known already. The reference client's `expected/catalog.json` shows the last state it holds.

The `file.agui.json` golden is a file the artifact store keeps ([`../agui.md`](../../agui/reasoning.md#typed-artifacts), ADR 0032): the artifact is one
`vymalo.artifact` activity (`evt-3`, in the agent's invocation) of `kind: "file"` with `href` (`/api/threads/<thread-id>/artifacts/<sha256>`),
`sha256`, `size`, `filename` and `preview: "image"`, and nothing of the file's bytes; the file is fetched from `href`. The reference client's
`expected/file.json` shows the activity among the messages.

Next: [part 6](ag-ui-streams-6.md).
