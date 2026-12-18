# Hand-offs, checkpoints, account erase

Procedures; handlers unmounted. Bodies are read without serde's messages, so no refusal quotes a word.

## Hand-offs: `src/handoffs.rs`, `tests/handoffs.rs`

`decideHandoff` (`POST /api/threads/{id}/handoffs/{n}`) is the owner's answer to a team's hand-off (ADR 0074). A note goes only with `edit`, members only with `redirect`. Refusals: 404; 422 `not_team_thread`, `bad_redirect`; 409 `no_pending_handoff`, `stale_handoff`; fixed-sentence 400.

## Checkpoints: `src/checkpoints.rs`, `tests/checkpoints.rs`

`decideCheckpoint` (`POST /api/threads/{id}/checkpoints/{n}`). The body is `{decision: "continue"}` and nothing else. Refusals: 404; 422 `not_team_thread`; 409 `no_pending_checkpoint`, `stale_checkpoint`; fixed-sentence 400.

## Erasing an account (ADR 0098): `src/account.rs`, `tests/account.rs`

`deleteAccount` (`DELETE /api/accounts/{account}?confirm=`) is a procedure, not REST. The erase runs in its own task, so a hang-up cannot leave an account half erased. Every answer is `no-store`. `AppError::Account`: 400 `confirmation_mismatch`, 409 `account_busy`. The request log writes the path and query as `…`, so the key is in no log line.
