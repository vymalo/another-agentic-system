# Schedules: where each rule is held

For agents. The page for people is [schedules](../../../docs/api/schedules-v1.md).

| Rule | Where | Test |
|---|---|---|
| Cron parse, next due, zones, DST, `at`, late firing | `orchestrator/crates/core/src/schedule.rs` (pure: every function takes the instant) | `core/src/schedule/tests.rs` (unit and proptest, brute-force scan) |
| Where a schedule lives (the port) | `orchestrator/crates/ports/src/schedules.rs`; `ScheduleStore` is a supertrait of `ThreadStore`, default methods answer `Unsupported` (SQLite, the inbox test double) | `ports/src/testkit/schedules.rs`, run by `ports/tests/schedule_conformance.rs` and `store-postgres/tests/schedules.rs` |
| The table | `store-postgres/migrations/0047_schedules.sql`, `store-postgres/src/schedules.rs` | the Postgres suite cannot skip |
| Owner predicate | in each store query, never in a handler | `another_owner_never_reads_or_deletes_it` |
| Fire once | `claim_schedule`: `UPDATE ... WHERE next_due = $armed` | `concurrent_claims_have_one_winner`, `two_workers_firing_the_same_schedule_make_one_message` |
| Firing as a message | `App::fire_into_thread` (the one seam) then `post_scheduled` or `create_thread_as`, origin `Origin::Schedule` | `app/tests/schedules.rs` |
| The worker | `ScheduleWorker` in `workers/src/schedules.rs` (over the `ScheduleFirer` trait that `App` implements in `app/src/workers.rs`), started in `bin/orchestrator/src/boot.rs` | `tick()` is driven by the tests through `fire_due_schedules(now, ..)` |
| Agent-kept rows | `ScheduleSource::Agent`, `Schedule.remote`; `store-postgres/migrations/0048_schedules_agent_source.sql` (`remote_id`, `next_due` NULL for them); `ScheduleStore::agent_schedules` | `an_agent_schedule_keeps_its_remote_id_and_is_never_due` |
| The agent's operations | `AgentClient::schedule_call` and `scheduled_firings` (default `NotOffered`), `agent-a2a/src/schedules.rs`, the card check in `agent-a2a/src/client.rs` | `agent-a2a/tests/schedules.rs` against `FakeAgent` with `FakeSchedules` |
| Create, list, delete at the agent | `App::create_schedule`, `merge_agent_state`, `delete_schedule` in `app/src/schedules.rs` | `app/tests/schedules.rs` (`an_agent_that_offers...`, `the_card_is_read_on_each_call...`, `the_agents_refusals...`) |
| Firings into the thread | `App::import_agent_firings`, `Input::ScheduleFired` (core, no job), `Inbound::agent_firing`; thread id from the schedule id (`firing_thread`) | `a_firing_the_agent_ran_is_told...`, `two_workers_reading_the_same_firing...` |
| 422 mapping | `api/src/problem.rs` (`AppError::Schedule`) | `api/tests/schedules.rs` |

## Deviations from the first plan, and why

* **The definition is a table beside the log, not events.** A thread's log exists only once the thread does, and the thread is made at the first firing. The firings are in the log (`user_message`, origin `schedule`).
* **The due time is a column read by polling, not an inbox timer row.** An inbox timer names a thread, and a schedule has none until its first firing. Polling is safe because `claim_schedule` is a compare and swap (invariant 3: stateless, any replica).
* **Roles are kept with the schedule** because a firing has no token.

## The agent-side seam

`ScheduleSource` is closed: `Orchestrator` and `Agent`. Every `match` on it lists both, so a third source fails to compile. Decisions held here:

* **Prefer the agent when offered; allow `source: "orchestrator"`; refuse an explicit `agent` that is not offered** (422). The card is read on each call (invariant 2). A card that cannot be read gives `orchestrator` when `source` is absent and an error when it is `agent`.
* **A row is kept even though the agent owns the clock**, so list, get and delete go through one API and one owner predicate. The row holds the person's timetable (informational) and the agent's id (`remote`), and no `next_due`: `due_schedules` never returns it and `fire_due_schedules` skips it by `match`.
* **The orchestrator is one caller at the agent.** The agent lists all of its schedules; the orchestrator looks up only the owner's rows. The agent's cap and limits are shared by all people.
* **Delete asks the agent first.** A row is never removed while a schedule may still fire at the agent. The create is compensated by a delete when the row cannot be stored. A crash between the two leaves a schedule at the agent with no row. It fires for no one, because the import ignores a context it has no row for. *Known limit.*
* **No new mechanism for learning of tasks the orchestrator did not start.** The orchestrator has no push notification endpoint for agents, so the worker polls `ListTasks` (`ScheduleConfig::agent_poll_interval`, `agent_lookback`, `agent_rows`; four pages of 50 per agent). The firing is dedupe-keyed, so polling needs no cursor and keeps invariant 3.
* **A firing is told, not sent.** `Input::ScheduleFired` appends the prompt (origin `schedule`) and the answer, starts no job and moves no state of an existing thread. A new thread is made `done` through `start_thread`. Its id is a function of the schedule id, so replicas that find the first firing together make one thread. `submit` refuses the input from a user.
* **Not offered on purpose:** an agent provisioned per person (`provisioned_per_person`). The registry's endpoint is not the person's agent. An endpoint on the compact wire (`Wire::Compact`) is also refused, until that wire carries the operation.

## The web screen

| Piece | Where | Held by |
|---|---|---|
| Page `/schedules` | `web/src/app/schedules/page.tsx`, `web/src/features/schedules/` | `*.dom.test.tsx` beside it, `web/e2e/schedules.spec.ts` |
| Refusal to field | `failureOf` in `features/schedules/lib/schedules.ts` (`at` of the 422 to the form field) | `schedules.test.ts`, the page's `it.each` |
| Mock | `web/mock/schedules.ts`, `POST /__mock/schedules`, `POST /__mock/schedules/fire?id=` | `web/mock/schedules.test.ts` |
| Reserved page path | `/schedules` in `RESERVED_PATHS` (`api/src/oauth.rs`) and `CLIENT_METADATA_RESERVED_PATHS` (`config/src/rules.rs`) | `the_reserved_paths_cover_what_the_edges_and_the_web_serve` (`bin/orchestrator/src/config/file.rs`) |
| Screens | `web/e2e/__screens__/*-schedules-*.png` (`pnpm screens`) | `tools/docs-check` reads the embeds |

The AG-UI projection writes the message's origin: `user_message_metadata` in `agui-projection/src/vocab.rs` sets `vymalo.origin` (`ORIGIN_KEY`) when it is not the chat. Held by `a_scheduled_user_message_shows_its_origin_in_its_start_metadata` (`tests/projection.rs`).
