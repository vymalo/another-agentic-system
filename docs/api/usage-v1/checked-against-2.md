# Usage: checked against, part 2

Part 2 of [Usage: checked against](checked-against.md).

- A test that passes on the code before this change (`unknown_members_beside_the_totals_and_inside_their_entries_are_ignored`, `orchestrator/crates/core/src/usage.rs`) shows the orchestrator read totals member by member. A build that predates `sandbox` takes the tokens as before.
- The web (`web/src/features/chat/lib/usage.ts`, `parseTotal`) reads `totals` of a `vymalo.usage_total` and ignores `sandbox`. No screen draws it.
- Not checked: a real coder in a real run pod writing these figures. Adam-rs ADR 0043 says its tests run commands as local processes under fakes.
- Not checked: a gateway or SDK that changes the numbers on the way. The SDK hands metadata numbers back as whole doubles, which the parse accepts.

**AG-UI 1.0 schema** (vendored): `TokenUsage` members and accounting. `RUN_FINISHED.usage` and `RUN_ERROR.usage` are arrays of it, one per provider and model, sub-agents' calls included. **`a2a-lf` 0.3.1** (`event.rs`): `TaskStatusUpdateEvent` has an optional `metadata` map beside `status`, so a report needs no message.

Continues in [part 3](checked-against-3.md).
