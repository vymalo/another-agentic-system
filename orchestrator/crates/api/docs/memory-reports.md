# Memory and answer reports

Procedures; handlers unmounted; every answer `no-store`; bodies read without serde's messages.

## Memory (ADR 0091): `src/memory.rs`, `tests/memory.rs`

`listMyMemories`, `createMyMemory`, `editMyMemory`, `deleteMyMemory`, `getMyMemorySettings`, `putMyMemorySettings`. No permission: the owner is the caller. Codes: `memory_disabled` 404, `invalid` and `too_long` 400, `too_many` and `too_many_agents` 409, `memory_unavailable` 503. [Page](../../../../docs/api/memory-v1.md).

## Answer reports: `src/answer_reports.rs`

`reportAnswer` (`POST /api/answer-reports`): 201 `{id}` with `thread.read`; 404 for a cloud thread not the caller's; 422 for a note over 500 characters, missing or oversized text, unknown `home` or `kind`, or a thread id that does not match the home. [Page](../../../../docs/api/answer-reports.md).
