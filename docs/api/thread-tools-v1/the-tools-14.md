# A2A extension: thread tools (v1): The tools, part 14

Part 14 of [A2A extension: thread tools (v1): The tools](the-tools.md).

*Built and tested (2026-10-02):* `crates/surface-thread-tools/tests/turn_output.rs` (accepted, replaced by a second call,
empty and oversize refused, refused once the thread is done or cancelled, refused for a token of another job and for another
token once one announced), `crates/core/tests/turn_output.rs` and the property test of `properties.rs` (the rule over any
sequence), `crates/app/tests/answers.rs`, and the whole loop in `crates/e2e/tests/thread_tools.rs` on both stores with the
fake agent's `turn-output` scripts (the `turn-output` golden of [`examples/`](../examples/README.md)).
