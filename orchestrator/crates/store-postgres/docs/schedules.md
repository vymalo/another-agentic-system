# Schedules

`PgStore` implements `ScheduleStore` over the table `schedules`, beside the log. `tests/schedules.rs` runs the conformance testkit and cannot skip.

| Migration | Adds |
|---|---|
| `0047` | the table. The limit of 50 is kept under an advisory lock of the owner (class `schd`); a firing is one `UPDATE ... WHERE next_due = $armed AND state = 'active'` |
| `0048` | `remote_id` and source `agent`: such a row has the agent's id and no `next_due`, so the dispatcher never fires it |
| `0077` | `state`, `stopped_reason`, `stopped_at`, `last_refusal`, `last_refusal_at`. `stop_schedule`, `stop_by_credential` and `stop_all_of` clear `next_due` |
| `0078` | `agent_deleted_at`, set by `mark_agent_copy_deleted` once the agent holds no stopped schedule |
| `0079` | `firing_until`: the claim sets it in the same statement and `end_firing` clears it. `firings_in_flight` counts the owner's unexpired marks; the account erase reads them after stopping schedules |
| `0081` | the stopped reason `missed`: `spend_unfired` and `skip_schedule` with no next slot stop a one-time schedule |

`begin_firing` sets `firing_until` for an agent-kept firing, which has no claim.
