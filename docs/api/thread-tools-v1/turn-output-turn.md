# Thread tools: the rest of the turn after `turn_output`

Part of [when `turn_output` is accepted](turn-output-rules.md).

**The rest of the turn.** Once a turn has an announced answer nothing else it says is the answer (a core rule, ADR 0031): a turn's message is `purpose: working` whatever the adapter read off its status, and the words of a `completed`, `input_required` or `auth_required` status that no message said become a `working` message (`out-<jti>-words-<n>`) ahead of the status, which keeps them as its `detail`. Words repeating the last words said are not said twice, so a `completed` carrying the announced answer says it once. A new message, a card's action or a rework starts a new turn.

**Order.** The call comes by HTTP and the agent's other words by its A2A stream, so a sentence stated just before the call may be logged after the announcement (working text either way). The agent finishes only after the tool answers, so the announcement precedes its closing words.

Tested in `crates/surface-thread-tools/tests/turn_output.rs` (accepted, replaced, empty and oversize refused, refused once done or cancelled or for a token of another job), `crates/core/tests/turn_output.rs` and the property test, `crates/app/tests/answers.rs`, and the loop in `crates/e2e/tests/thread_tools.rs` on both stores (the `turn-output` golden of [`examples/`](../examples/README.md)).
