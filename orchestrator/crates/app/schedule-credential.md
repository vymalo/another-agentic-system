# The credential of a schedule

Part of [schedules](schedules.md).

A schedule records `credential`: `person`, or `api_key` with the key's id. `create_schedule` reads it from `Requester::key_id()`. A key-made schedule keeps no roles. `App::schedule_principal` is who a firing acts as: for a key, the key read again now, with roles, scopes and expiry. A gone or expired key refuses the firing. A first time at or after the key's expiry is refused (`schedule_outlives_key`). A schedule made with an API key is always the orchestrator's: `source: "agent"` is 422 `agent_schedules_not_for_keys`. Test: `tests/schedule_credential.rs`.
