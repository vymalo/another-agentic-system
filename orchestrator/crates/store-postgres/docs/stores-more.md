# Stores over their own tables, continued

Every table keyed by a person names the column `owner`, so `orch_owner_move()` moves it. Statements bind values and name the owner.

| Migration, table | Adapter and rules |
|---|---|
| `0073_rate_buckets` | `PgRateLimiter` (`src/rate_limit.rs`). A row is a token bucket: key, tokens left, the caller's millisecond of the last take, whether it got a token, expiry. A take is one `INSERT ... ON CONFLICT DO UPDATE` refilling by the caller's clock, so racing replicas cannot both take the last token. It also deletes up to 20 rows past `expires_at` (database clock plus two minutes), `SKIP LOCKED`. Nothing of a person is in a row |
| `0080_rate_buckets_debt` | Lets `rate_buckets.tokens` go below zero, to minus 4294967295 at the lowest, for `RateLimiter::charge`: a take of several tokens, a debt bounded by minus the bucket's capacity, or a refund. Still one statement per charge |
| `0060_cloud_agents` | `PgCloudAgents` (`src/cloud_agents.rs`, ADR 0131). Key: the agent's platform name. The form is `jsonb` and never logged. `lock` holds a transaction open on `pg_advisory_xact_lock(CLOUD_AGENT_OWNER_LOCK_CLASS, hashtext(owner))` with `SET LOCAL lock_timeout` as the wait; a replica that times out gets `Busy`. Dropping the guard rolls back |
| `0093_cloud_agent_invitations` | `PgCloudAgents` as `CloudAgentSharing` (`src/cloud_agent_sharing.rs`). One row is an invitation and the member it made (`owner`, NULL while open). Only the digest of the code is kept. `accept_invitation` is one conditional `UPDATE`, so of many callers one wins. The rows go with the agent |
| `0094_answer_reports_created` | The index of `answer_report_summaries`, the list of everybody's reports on an answer, newest first |
| `0064_person_blocks` | `PgPersonBlocks`: a partial unique index holds one standing block per person; `block` is one `INSERT ... ON CONFLICT DO NOTHING`. Built when the file has `killSwitch` |
| `0066_person_profiles` | `PgProfileAssignments`: primary key on `owner`; `assign` is one upsert. Built when the file has `limits` |
| `0104_person_skills` | `PgSkillLibrary` (`src/skill_library.rs`, ADR 0140). One row is a skill. An insert or a change counts under `pg_advisory_xact_lock(SKILL_OWNER_LOCK_CLASS, hashtext(owner))`, and a change is a compare and swap on `revision`. Built when the file has `cloudAgents.skills.library` |
| `0069_answer_reports` | `answer_reports` (question and answer text, kept 90 days); six `ThreadStore` methods; the sweep uses `SKIP LOCKED` |
| `0092_safety_stops` | `safety_stops` (person, thread, agent, check, time; kept 90 days; no foreign key, so it outlives the thread); four `ThreadStore` methods; the sweep uses `SKIP LOCKED` |
