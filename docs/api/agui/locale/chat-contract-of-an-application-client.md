# AG-UI binding: Locale (13 of 14)

[All parts](../locale.md)

## Chat contract of an application client

What an application that embeds the orchestrator (`orch-embed`) or reaches it through a cloud
adapter relies on, the same on both. The HTTP binding already has each piece: replay is
`Last-Event-ID` ([Connect binding](../connect-binding/connect-binding.md#connect-binding)), the client message id is the AG-UI `messageId`
of a user message, and the version gate is [client-version.md](../../client-version.md).

| Piece | Contract |
|---|---|
| **Replay from a seq** | A client that holds frames up to the last `id:` it saw asks for the rest. Everything the log says up to that `seq` is folded and not said; the stream then starts with the opening frames of the run that is open (`RUN_STARTED`, the open `SUBAGENT_STARTED`, a `STATE_SNAPSHOT`) and goes on with the frames after it. Only a frame with a resume id is a point to resume from. Embedded: `Embedded::stream_agui_from(thread, after)`. |
| **Client message id** | The application names a message it sends (`messageId`). Sending it again under the same id is the same message: the thread holds it once and the answer is the logged message. Embedded: `Embedded::post_message_with_id`. A retry is not new work and is not counted against a limit. |
