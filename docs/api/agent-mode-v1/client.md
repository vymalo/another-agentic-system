# Agent mode: the client

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## The client

`forwardedProps["vymalo.mode"]` on an AG-UI run. `PATCH /api/threads/{id}` takes `mode` as the thread's default (additive; `null` clears it). **The message wins, then the thread, then the agent's default**, when a new task starts. The names `vymalo.mode` and `mode` on the thread are the orchestrator's; adam decided the URI, card and message.

**The name** on `PATCH` and `forwardedProps` is any non-blank string of at most 64 bytes with no control characters (else `400`). It differs from model pick's alphabet (`a-z0-9._-`) because adam requires only a non-blank name and a folder's `modes/<name>.md` names vary; whether the card offers it is the `422`'s job.
