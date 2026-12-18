# Embedded tests

No database, no network, except as noted.

| File | Proves |
|---|---|
| `tests/engine.rs` | an `EngineAgentClient` over an engine on adam's SQLite store and `MockModel`. The card lists the models, `steer/v1`, `questions/v1`, `approvals/v1`. Reasoning and answer give live and whole envelopes under the mapping's keys. The picked model reaches the model and the usage report. A host tool waits for approval, then runs after the next yes with the root run id. A cancel ends a waiting run, and a later steer fails. An unlisted effort, an unknown model or a release fails with nothing reaching the model |
| `tests/questions.rs` | a `questions/v1` round trip, a refused answer with its code, Not now |
| `tests/approvals.rs` | a hook holds a call; the ask is data before the pause, once. Allow runs the call once and a resend runs nothing. A refusal needs no reason. Cut or missing arguments are flagged. A fast run that ends early still says its answer, read from the store |
