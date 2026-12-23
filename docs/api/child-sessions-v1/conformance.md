# Child sessions: conformance

Part of [child sessions (v1)](../child-sessions-v1.md).

An agent that lists the extension is tested for:

- a card with the params and `agents[].config`; a malformed config is none and the helper stays offered.
- an activated parent reports `opened`, `reported`, `closed` for a session its model starts, and its tasks carry the sessions object.
- a person's `start` answers with round 1 in a new child context and reports `opened` by the person; no description is `InvalidParams`.
- `start.config` within limits is reported everywhere; unknown, out of bounds or non-integer is `InvalidParams`.
- an `edit` changes an idle session's config at once (a `round` event with the whole config) and a working one's at its next step. `null` resets; bad values are `InvalidParams`.
- `close` with `delete`: `closed` with `deleted: true`, never listed, place freed, context and rounds `TaskNotFound`.
- past the working-rounds or most-rounds limit: `UnsupportedOperation` with words.
- a message to an idle session starts round 2 in round 1's conversation. To a working one it is delivered into the round, a steer only under `steer/v1`.
- failed, `blocked` and canceled rounds are reported so; `CancelTask` idles a kept-open session; after a close a message is refused.
- without activation a child context is `InvalidParams` and the parent's task carries nothing.

The orchestrator runs against the fake agent's word `child-sessions` and a WireMock agent (`dev/wiremock/sessions`, `cargo xtask dev e2e child-sessions`).
