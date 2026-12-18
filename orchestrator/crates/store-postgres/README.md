# orch-store-postgres

The Postgres implementation of the orchestrator's `ThreadStore` (and its prompt library and team presets),
`Wakeup`, `UsageLedger`, `UserToolServerStore` and `PendingAuthorizations` ports (`tokio-postgres` and `deadpool-postgres`, `LISTEN/NOTIFY`,
embedded migrations). Until sys#382 E1c it was on sqlx 0.9: [What changed with the driver](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/crates/store-postgres/README.md#what-changed-with-the-driver).

## Where it sits

An **adapter** of the ports in [`orch-ports`](../ports/README.md), checked by
that crate's conformance testkit
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)).
Postgres holds the only persistent state of the orchestrator: the thread
event log, the outbox and the inbox
([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)), and
the definitions of the MCP servers people add themselves
([ADR 0046](../../../docs/architecture/09-architecture-decisions.md):
no secret, and no event of the log records them).
Only the binary ([`orchestrator`](../../bin/orchestrator/README.md)) depends on
it.

## Features and environment

No Cargo features. The crate reads no environment variables of its own; a connection string is completed from the `PG*` variables and the password file by `orch-pg-connect`, as sqlx completed it.

**Schedules (issue #414).** `PgStore` implements `ScheduleStore` over the table `schedules` (migration `0047`), beside the log. The limit of 50 is kept under an advisory lock of the owner (class `schd`), and a firing is one `UPDATE ... WHERE next_due = $armed AND state = 'active'`. Migration `0077` adds `state`, `stopped_reason`, `stopped_at`, `last_refusal` and `last_refusal_at`; `stop_schedule`, `stop_by_credential` and `stop_all_of` clear `next_due`. Migration `0078` adds `agent_deleted_at`, set by `mark_agent_copy_deleted` once the agent no longer holds a stopped schedule. Migration `0079` adds `firing_until`. The claim sets it in the same statement, and `end_firing` clears it. `firings_in_flight` counts the owner's unexpired marks, and the erase of an account reads them after it stops the schedules. `spend_unfired` clears `next_due` without a firing. `tests/schedules.rs` runs the conformance testkit and cannot skip.

Migration `0048` adds `remote_id` and the source `agent`: such a row has the agent's id and no `next_due`, so the dispatcher never fires it.

## See also

[`orch-ports`](../ports/README.md), [`orch-e2e`](../e2e/README.md).

**BREAKING for an implementer of `RunBindingStore` (ADR 0108):** `PgRunBindings` implements `end(run, ended_at, sweep_before)` in place of `delete`, `person_of(run, ended_after)`, and `get` returns live bindings only; an ended run is bound again only by the same agent and person (the model may change; any other bind drops the tombstone and is a `Conflict`). The two statements of `end` (the `UPDATE` and the sweep `DELETE`) are idempotent and need no transaction.

## Questions

Migration `0049_questions` adds the event kinds `questions_asked` and `questions_answered` to the check on `events.kind`.
Migration `0050_tool_approvals` adds `tool_approval_asked` and `tool_approval_answered` (`approvals/v1`, ADR 0135).

## The file age sweep

Migration `0056_thread_files_erased` adds `thread_files_erased (thread_id, erased_at, purged_at)`, one row per thread whose files the
age sweep erased (ADR 0094, slice R5); it goes with the thread (`ON DELETE CASCADE`). `PgStore::idle_threads_with_files` reads the idle
threads whose files are still to go. `mark_files_erased` sets the mark only while the thread has the `updated_at` the sweep read
and no live job. `finish_files_erased` records the removal. `files_erased` is what the API reads to answer "erased". The case is
`file_age_sweep_marks_idle_threads_and_only_while_they_stand` of the conformance suite.

## The inbox sweep

Migration `0055_inbox_finished` adds the partial index `inbox_finished ON inbox (updated_at) WHERE status IN ('applied', 'expired', 'dead')`
(ADR 0094, slice R2). `PgStore::delete_finished_inbox` deletes the oldest finished rows last changed before a cut, at most a batch at a time.
It locks them `FOR UPDATE SKIP LOCKED`, so replicas that sweep at once never delete a row twice and never wait for each other.
`delete_idle_watches` does the same for the watches of a thread that has no live job and was idle before the cut. The cases are in the
thread-store conformance suite (`tests/conformance.rs`): `finished_inbox_rows_older_than_the_age_go_and_the_rest_stay`,
`the_inbox_sweep_takes_one_batch_at_a_time`, `inbox_sweepers_at_once_remove_each_row_once` and
`idle_watches_go_and_the_watches_of_a_live_job_stay`. `InboxItem::updated_at` is read from the column of that name.

## Usage by day and kind

Migration `0054_usage_day_and_kind` adds `usage_tasks.day` (`YYYY-MM-DD`, UTC, inside the row's `month`) and `usage_tasks.kind` (the closed set of
`orch_core::UsageKind`) for `UsageLedger::breakdown` (ADR 0065, amended 2026-12-11). It backfills both from the log event a row's `seq` names. A row of an erased thread
goes to the first day of its month, as kind `agent`. The months' totals do not move: a test (`migration_0054_...` in `tests/usage_ledger.rs`) holds the sums equal before and after.
A row an older build wrote without a day, or moved to another month, is read as the first day of its month.

## Team log

Migration `0065_team_summary` adds the event kind `team_summary` to the same check. Migration `0053_team_log` adds the ten team event kinds to the check on `events.kind` (ADR 0074). It also adds `team_member_bindings`,
one row per `(thread_id, member)` with a foreign key to `threads`. A unique index keeps a context to one member of a thread.
`PgStore` implements `TeamBindingStore` on it (`src/team_bindings.rs`).

## Account links

Migration `0051_pending_link_target` widens the check on `user_tool_oauth_pending.server` (ADR 0064). A pending authorization can
now be for a person's link to an external account (`link:github`). It can still be for an MCP server (`u-` and ten characters).
No row is rewritten. `PgPendingAuthorizations` keeps the target as that text.

Migration `0058_usage_kept` adds `usage_tasks.keep_until` and a partial index on it (ADR 0098). `pseudonymise_erased` puts the rows of an erased person that name no thread under a pseudonym, and sets the time. `sweep_kept` deletes the rows whose time has come, in batches, with `SKIP LOCKED`.

Migration `0073_rate_buckets` adds the table `rate_buckets` and `PgRateLimiter` implements `RateLimiter` over it (`src/rate_limit.rs`, ADR 0064 amendment). A row is a token bucket. It has the key, the tokens left and the caller's millisecond of the last take. It also says whether that take got its token and when the row expires. Migration `0080_rate_buckets_debt` lets the tokens go below zero, to minus 4294967295 at the lowest: `RateLimiter::charge` can take several tokens, owe a bounded debt (down to minus the bucket's capacity) or give tokens back. A charge is one `INSERT ... ON CONFLICT DO UPDATE` that refills by the caller's clock, so replicas that race on one key cannot both take the last token. The same statement deletes up to 20 rows whose `expires_at` (the database's clock plus two minutes at each take) has passed, with `SKIP LOCKED`. Nothing of a person is in a row. Tests: `tests/rate_limit.rs` and the conformance in `tests/conformance.rs`.

Migration `0057_account_links` adds the table `account_links` and `PgAccountLinks` implements `AccountLinks` over it
(`src/account_links.rs`, ADR 0064, slice 3a of sys#279). A row has the person (`owner`), the provider, the provider's id of the
account, its login, the state (`linked` or `needs_relink`) and two times. It holds no token: the tokens are sealed in the secret store.
Two keys are the port's rules. `PRIMARY KEY (owner, provider)` keeps one link per person and provider. `UNIQUE (provider, external_id)`
keeps one account to one person: a second person who offers it fails the constraint, and the adapter reads that as `AccountTaken`.
Of any number of people who link one account at once, the index lets one through. `put` is one `INSERT … ON CONFLICT (owner, provider) DO UPDATE`,
and `mark_needs_relink` is one `UPDATE` that names the owner, the provider, the account and the state `linked`.
Every statement binds its values and names the owner. The id is stored as the signed number with the same bits. There is no foreign key and no
link to `threads`: deleting a thread leaves a link alone. The column is named `owner`, so `orch_owner_move()` moves it with the other tables.
A write waits two seconds for a lock (`ACCOUNT_LINKS_LOCK_TIMEOUT`). `tests/account_links.rs` has the cases of this adapter, and
`tests/conformance.rs` runs `account_links_conformance!`. The binary wires no link store yet: that comes with the routes.

Migration `0061_api_keys` adds the table `api_keys` and `PgApiKeys` implements `ApiKeys` over it (`src/api_keys.rs`, ADR 0083). A row holds the SHA-256 digest of a key and its last four characters, never the key. `insert` takes the person's advisory lock, deletes their expired keys, counts the rest and inserts, so the cap holds with many writers. `tests/conformance.rs` runs `api_keys_conformance!`. Migration `0067_api_key_authentication` adds the kept `roles` and `last_used_at`, and `find` and `touch` read and write them. Migration `0075_api_key_roles_mode` adds `roles_mode` (`snapshot` or `follow`); `find_by_id` reads a good key by its id. The binary builds it where it serves routes.

Migration `0074_person_roles` adds the table `person_roles`, one row per person, and `PgPersonRoles` implements `PersonRoles` over it (`src/person_roles.rs`, draft ADR amendment to ADR 0083). `record` is one upsert whose `DO UPDATE` carries the condition: a different set, or a write at or before the caller's `stale_before`. Of any number of callers at once with one new set, exactly one writes. The column is `owner`, so `orch_owner_move()` moves it. `tests/conformance.rs` runs `person_roles_conformance!`. The binary builds it where it serves routes and the deployment reads a roles claim.

Migration `0062_signup_invitations` adds the tables `signup_invitations` and `signup_admissions`, and `PgSignupInvites` implements `SignupInvites` over them (`src/signup.rs`, issue #295). A row holds the SHA-256 digest of a token, never the token. `redeem` is one statement (a conditional `UPDATE` feeding the `INSERT` of the admission), so of many callers one wins. `signup_admissions.owner` is named `owner`, so the owner-key migration moves it. `tests/conformance.rs` runs `signup_conformance!`. The binary builds it when the file has a `signup` section.

## Push notifications

Migration `0052_notifications` adds `notification_devices`, `notification_settings`, `notification_thread_levels` and
`notifications` (ADR 0077). `PgStore` implements `NotificationStore` over them, in `src/notifications.rs`. A write takes the
owner's advisory lock (class `notf`), which keeps the limit of ten devices and the once-only registration. Migration
`0059_notification_device_digest` replaces the address columns of `notification_devices` with `address_digest`, a keyed digest. **The store
never holds an address.** The application seals it in the secret store. It dropped the old rows, of which none could exist (no route wrote a
device before). The tables have no foreign key to `threads`: the thread's deletion calls
`erase_thread_notifications`. `tests/notifications.rs` runs the conformance suite and cannot skip.

Migration `0063_notification_presence` adds the outbox kind `notify` (the `outbox_kind_check` constraint). It adds `notification_presence` too: a lease of a device on a thread, with `(device, thread)` as the key and `lapses_at` as its end. A renewal sweeps the person's lapsed leases and takes no owner lock. A device's removal deletes its leases, as the erasure of a thread and of a person do. `enqueue_outbox` inserts outbox rows for a thread with no event and no version bump, and leaves a row whose id is held.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- What changed with the driver
- Tests

## Cloud agents

Migration `0060_cloud_agents` adds the table `cloud_agents` and `PgCloudAgents` implements `CloudAgentStore` over it (`src/cloud_agents.rs`, ADR 0131). A row has the agent's id, which is its name on the platform and the key. It also has the person (`owner`), the kind, the form and the time. The form is `jsonb` and holds the person's instructions, so it is never logged. `lock` takes `pg_advisory_xact_lock(CLOUD_AGENT_OWNER_LOCK_CLASS, hashtext(owner))` in a transaction it holds open, with `SET LOCAL lock_timeout` as the wait: a replica that cannot take it in time gets `CloudAgentStoreError::Busy`. Dropping the guard rolls the transaction back and frees the lock. The tests are in `tests/cloud_agents.rs`, and two of them run two pools.

Migration `0064_person_blocks` adds the table `person_blocks`, and `PgPersonBlocks` implements `PersonBlocks` over it (`src/blocks.rs`, issue #295). A partial unique index holds one standing block per person, so `block` is one `INSERT ... ON CONFLICT DO NOTHING`. `person_blocks.owner` is named `owner`, so the owner-key migration moves it. `tests/conformance.rs` runs `blocks_conformance!`. The binary builds it when the file has a `killSwitch` section.

Migration `0066_person_profiles` adds the table `person_profiles`, and `PgProfileAssignments` implements `ProfileAssignments` over it (`src/profiles.rs`, issue #282). The primary key on `owner` holds one profile per person, so `assign` is one upsert. `tests/conformance.rs` runs `profiles_conformance!`. The binary builds it when the file has a `limits` section.

Migration `0068_thread_import` adds the event kind `thread_imported` to the check on `events.kind` (`thread-import/v1`).

Migration `0069_answer_reports` adds the table `answer_reports` (the reports on an answer, with the question and the answer text, kept 90 days). `PgStore` implements the four `ThreadStore` methods over it; the sweep locks with `SKIP LOCKED` as the inbox sweep does.

Migration `0072_run_limited` adds the event kind `run_limited` to the check on `events.kind` (a run a limit deferred or stopped, `docs/api/limits.md`). The deferral itself is the job ledger's `deferred_until` and the delegation row's `next_attempt_at`: no column.
