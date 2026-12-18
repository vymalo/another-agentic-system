# Webhooks and timers

Back to [Context and scope](../03-context-and-scope.md).

| Protocol | In | Out | Status |
|---|---|---|---|
| Webhooks | GitHub CI results (HMAC) and a generic signed shape, through the inbox | Slack posts, outgoing webhooks | Partial: inbound built; Slack events not designed |
| Timers | Scheduled events: CI and verifier deadlines, a person's schedules | New timers (`Schedule`) | Partial: built |
| Chat API (legacy) | `createThread`, `postMessage` | the log as `Event` JSON over SSE | Removed 2026-09-30 |

## Webhooks

`orch-surface-webhook` serves the generic shape (`POST /webhooks/ci`, slice 6) and GitHub (`POST /webhooks/github`, slice 9), ADR 0017, [webhooks](../../api/webhooks.md). The route verifies the signature and calls `App::receive`, which stores the report. The `InboxWorker` applies it.

## Timers

Timers are inbox rows, armed by `Schedule` in the commit that asks for it, applied as `TimerFired` (ADR 0016, slice 5). The CI and verifier deadlines are timers.

A person's schedules are not inbox timers: a schedule has no thread until its first firing. The due time is a column that the schedule worker moves with one compare-and-swap. When the agent's card lists `schedules/v1`, the agent keeps the clock and the worker reads its firings by `ListTasks` ([schedules](../../api/schedules-v1.md)).

## Chat API

`orch-surface-chat-api` and its feature are gone. Naming `chat-api` in `ORCH_SURFACES` is a startup error. AG-UI is the one user-facing door.
