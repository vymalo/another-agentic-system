# The host trait

`ScheduleHost` asks for:

| Method | Gives |
|---|---|
| `schedule_store()` | the `ScheduleStore` port |
| `agent_client()` | the `AgentClient` port, for `schedule_call` |
| `clock_now()` | the application's clock |
| `new_id_bytes()` | 16 unique bytes for a schedule id |
| `endpoint_of(agent)` | where the registry reaches an agent, if listed |
| `provisioned_per_person(agent)` | whether the agent is provisioned per person |
| `offers_schedules(endpoint)` | whether the live card lists `schedules/v1` |

**Stays in `orch-app`:** firing puts a message in a thread, which needs the dispatcher. So `fire_due_schedules`, `fire_into_thread` and the import of an agent's firings stay, using `firing_thread` and `schedule_store_error` from here.

**Tests:** three unit tests (error classes, `firing_thread`); the flows run over a real `App` on the memory ports in `orch-app`'s `tests/schedules.rs`. `cargo test -p orch-schedules -p orch-app`.
