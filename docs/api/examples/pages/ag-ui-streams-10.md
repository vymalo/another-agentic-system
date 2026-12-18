# Golden event transcripts: AG-UI streams, part 10

Part 10 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `working.agui.json` golden is working text and the turn's answer a viewer reads ([`../agui.md`](../../agui/the-agent-s-words.md#the-agents-words), ADR 0031):
the two assistant messages of the turn say what they are for on their `START`, `msg-3` `metadata["vymalo.purpose"]: "working"` (the sentence before
the command) and `msg-5` `"answer"` (the reply that ends the turn), the status that repeats the answer says no more, and a
message that is not marked has no member. The reference client reads both as plain assistant messages (`expected/working.json`).

Next: [part 11](ag-ui-streams-11.md).
