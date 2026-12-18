# What a message carries

| Member | Meaning | Page |
|---|---|---|
| `metadata["vymalo.purpose"]` ([ADR 0031](../../../architecture/09-architecture-decisions.md)) | on a `TEXT_MESSAGE_START`: `"working"` or `"answer"`; a live message that turns out to be working text says so on its `END` | [the agent's words](../the-agent-s-words/outbound-log-event--ag-ui-continued.md#the-agents-words) |
| `metadata["vymalo.at"]` (2026-10-07) | on the person's `TEXT_MESSAGE_START` and an invocation's `SUBAGENT_STARTED`: when the log event happened (RFC 3339, the event's `at`). The runtime would stamp the time the frame reached the browser, which for a log read again is the moment of opening, the same for every message; a client that shows a time shows this one and falls back to its own for an older orchestrator. A shared thread's reader projection keeps the event's `at`, and an event a reader may not see is replaced by an inert one with the same `at`. No other event carries it: an activity says its own `at` in its content | |
