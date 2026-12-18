# Thread tools: the relay as built

Part of [attached servers](attached-servers-and-the-relay-slice-8.md).

![A relayed call, listed then called](relay-flow.svg)

As `RelayTools` does it (verified by `crates/surface-thread-tools/tests/relay.rs`, `crates/e2e/tests/tool_relay.rs`, both stores).

- **What is the relay's to answer.** A name is the relay's when it is `<server>__<tool>` of a server the deployment lists, offered for the caller's agent, attached to the thread, whose allow-list (if any) names the tool, and that fits the name rule. Anything else no provider owns, so `-32602`. A detached server, one not offered for the agent, a tool left out by the allow-list, `<server>___x`. Nothing reaches a server and no step is written. A tool no allow-list names that the server lacks is the server's to refuse. The call goes upstream and its JSON-RPC error is a failed step.
- **The step's id** is `tool-<callId>` when `callId` is usable (1 to 256 bytes, no control character, short enough for a step id), so a retry is the same step (the ledger coalesces it; upstream is called again); else `tool-<uuid>`. `parentStepId` is the agent's own id, prefixed with the task id as the adapter did when logging the agent's steps, so the step nests under `<task id>/<parentStepId>`. With no task or parent the step is at the top, where the agent's own top steps are.
- **The step is attributed** to the calling agent with the revision serving its task: one `start` and one `end`. In `blocked` and `verifying` the core drops a step, so a call then has none; in a finished thread the call is not made.

More: [calls and wording](relay-built-calls.md).
