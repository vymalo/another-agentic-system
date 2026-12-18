# Event transcripts: mentions and asked agents

Part of [golden event transcripts](../README.md).

| File | Script | Ends in |
|---|---|---|
| `mentions.events.json` | `\u{1F604} @coder echo the build, please` through the run route to `plain` (`mentions/v1`), `forwardedProps["vymalo.mentions"]` naming `coder` at UTF-16 offsets 3 to 9 (the emoji is two units): the `user_message` records the reference as sent in `data.mentions` beside the consumer's ids. What the agent receives is `crates/e2e/tests/mentions.rs`'s business ([ADR 0026](../../../architecture/09-architecture-decisions.md)) | `done` |
| `ask-agent.events.json` | `coordinate @coder>researcher @researcher!fail -- go` to `plain` (`mentions/v1`, `thread-tools/v1`) which uses `ask_agent` ([ADR 0026](../../../architecture/09-architecture-decisions.md)): it asks `coder` to coordinate with `researcher` (`ask_started` 1 by `main`, depth 1; 2 by `ask:1`, depth 2, `parentStepId` `ask-1`; `ask_finished` 2 then 1, `completed`), then asks `researcher` for something that fails (`ask_started` 3, `ask_finished` 3 `failed`, "scripted failure"), and ends with one artifact saying what the three calls gave. Asked agents' work is not the thread's | `done` |
