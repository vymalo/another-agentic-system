# Memory and answer reports

Procedures; handlers unmounted; every answer `no-store`; bodies read without serde's messages.

## Memory (ADR 0091): `src/memory.rs`, `tests/memory.rs`

`listMyMemories`, `createMyMemory`, `editMyMemory`, `deleteMyMemory`, `getMyMemorySettings`, `putMyMemorySettings`: no permission, the owner is the caller. `putThreadMemory` (`PUT /api/threads/{id}/memory`): 200 `{on}`, with `thread.write` over the caller's own thread; 422 for a thread that never has memory. Codes: `memory_disabled` 404, `invalid` and `too_long` 400, `too_many` and `too_many_agents` 409, `memory_unavailable` 503. [Page](../../../../docs/api/memory-v1.md).

## Answer reports: `src/answer_reports.rs`

`reportAnswer` (`POST /api/answer-reports`): 201 `{id}` with `thread.read`. 404 for a cloud thread not the caller's. 422 for a note over 500 characters, missing or oversized text, unknown `home` or `kind`, or a thread id that does not match the home. [Page](../../../../docs/api/answer-reports.md).

`list_answer_reports_for_service` lists everybody's reports without their text ([contract](../../../../docs/api/answer-reports/service.md)). `open_answer_report_for_service` opens one with its text. They authenticate nobody: mount them only behind `orch_credential_broker::report_router`.

## Safety stops: `src/safety_stops.rs`, `tests/safety_stops.rs`

`listSafetyStops` (`GET /api/admin/safety-stops`): 200 `{stops}`, the newest 500, with `person.block` or `admin`. [Page](../../../../docs/api/safety-stops.md).

## Approvals: `src/approvals.rs`

`answerApproval` (`POST /api/threads/{id}/approvals/{callId}`): 200 `{callId, decision, seq}`, as `Input::Approval` through `App::submit`, so the owner-only rule, the tier and the 409 codes are the engine's. 400 for a decision that is not `allow` or `refuse`, or a `reason` with `allow` or over 500 characters. `listPendingApprovals` (`GET /api/threads/{id}/approvals`): the call `job.approval.open` names, with the words of its `tool_approval_asked`. [Page](../../../../docs/api/approvals-v1/answer.md#over-the-client-api).
