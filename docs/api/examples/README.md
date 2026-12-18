# Golden event transcripts

What the real orchestrator emits, one file per scripted agent behaviour. They pin the meaning of events (kinds, `agent_status` spellings, failure shape, message finality), which [`chat.cstack`](../../../orchestrator/schema/chat.cstack) cannot: `EventData` is an untyped bag there. They are the log itself, which the AG-UI streams project.

- Transcripts: [basic](pages/transcripts-basic.md), [follow-ups](pages/transcripts-followups.md), [gates](pages/transcripts-gates.md), [surfaces](pages/transcripts-surfaces.md), [steps](pages/transcripts-features.md), [output](pages/transcripts-output.md), [tools](pages/transcripts-tools.md), [mentions](pages/transcripts-mentions.md), [forks](pages/transcripts-forks.md), [sessions](pages/transcripts-sessions.md), [feeds](pages/transcripts-checks.md), [producer](pages/transcripts-producers.md).
- [AG-UI streams](pages/ag-ui-streams.md): the frames a viewer is shown for the same logs, with the run and connect responses.
- [`thread-markdown/`](thread-markdown/): vectors of [`thread-markdown-v1.md`](../thread-markdown-v1.md): an `<name>.export.json` and the `<name>.md` a client writes from it, byte for byte (`web/mock/thread-markdown.test.ts`).
- [`prompts/`](prompts/): vectors of [`prompts-v1.md`](../prompts-v1.md), read by `orch_core::prompt`, `orch-api` and `web/mock/prompts.test.ts`. A string `{"$concat": [piece, ...]}` is the pieces joined (a piece is a string or `{"$repeat": text, "times": n}`): expand it first.
