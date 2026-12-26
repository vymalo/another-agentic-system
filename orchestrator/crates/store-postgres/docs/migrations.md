# Migrations

Event kinds are checked on `events.kind`; a new kind widens the check.

| Migration | Adds |
|---|---|
| `0047`, `0077`, `0078`, `0079`, `0048` | schedules: [see schedules](schedules.md) |
| `0049_questions`, `0050_tool_approvals` | kinds `questions_asked`, `questions_answered`; `tool_approval_asked`, `tool_approval_answered` (ADR 0135) |
| `0051_pending_link_target` | widens the check on `user_tool_oauth_pending.server` to `link:github` (ADR 0064); MCP servers stay `u-` and ten characters; no row rewritten |
| `0052`, `0059`, `0063` | [notifications](notifications.md) |
| `0053_team_log`, `0065_team_summary` | the ten team kinds (ADR 0074), `team_summary`; `team_member_bindings` (one row per `(thread_id, member)`, foreign key to `threads`; a unique index keeps a context to one member). `PgStore` implements `TeamBindingStore` (`src/team_bindings.rs`) |
| `0054_usage_day_and_kind`, `0058_usage_kept` | [usage](usage.md) |
| `0055_inbox_finished`, `0056_thread_files_erased` | [sweeps](sweeps.md) |
| `0057`, `0061`, `0067`, `0074`, `0075`, `0062`, `0073`, `0060`, `0064`, `0066`, `0069` | [stores](stores.md), [more](stores-more.md) |
| `0068_thread_import` | kind `thread_imported` (`thread-import/v1`) |
| `0072_run_limited` | kind `run_limited` ([limits](../../../../docs/api/limits.md)); the deferral is the ledger's `deferred_until` and the delegation row's `next_attempt_at`, no column |
| `0083_github_deliveries` | `github_deliveries` (the dedupe keys and the rows the hourly limits count, per App hook) and the inbox kind `github_event` (ADR 0136). `PgStore` implements `GithubDeliveryLedger` (`src/github_apps.rs`): one transaction under the App's advisory lock |
| `0085_comments` | `comments` and `pins` (rows of a thread, both `ON DELETE CASCADE`; at most 20 pins and 1000 comments a thread, kept by the store under the thread's row lock) and the kind `comment_changed` (ids and counts, never the text). `PgStore` implements `CommentStore` (`src/comments.rs`) |
| `0087_hook_threads` | `threads.hook_origin` (JSON text: repository, number, event; NULL for every other thread) and a partial index on it. A hook thread has no row in the owner's list or the search; `list_hook_threads` lists it. Adds a column and an index, writes no row |
| `0088_model_keys` | `model_key_people` (the opaque id the vault knows a person by, moved with the owner), `model_keys` (a row per person and provider: the version of the key in the vault, the state, the models the last check listed, the daily cap and the last use) and `model_key_events` (the trail: set, replaced, refused, deleted, cap_changed). **No key, no part of one and no hash is in either**; the key is in the vault. Three new tables, no change to another. `PgModelKeys` implements `ModelKeyStore` (`src/model_keys.rs`) |
| `0089_model_key_locks_holder` | Renames `model_key_locks.token` to `holder`: a random id of the lease holder, never key material. A rename only, no row changes. |
| `0090_thread_purges_owner` | `thread_purges.owner`: whose deleted thread a purge row is, so the sweep can erase that person's files too. NULL for older rows and after an account erase. Adds a nullable column, rewrites no row |
| `0095_thread_changes` | `threads.changed_in` (the id of the transaction that last changed what the list shows) and `thread_removals` (one row per erased thread, for 91 days), both written by triggers, so an older replica leaves them too. `thread_changes` reads them ([thread changes](thread-changes.md)). A constant default and a new table, rewrites no row |
| `0096_projects` | `projects`, `project_people` (`owner` is the person; who left keeps a row with `left_at`, and an erased person's has no `owner`) and `project_invitations` (the SHA-256 digest of each code). New tables, rewrites no row |
| `0097_memory_tools` | `user_memories.conversation` (the thread an agent saved the note in; no foreign key, so a note outlives it) and the kinds `memory_switched` and `memory_noted` (the switch, and a note's id with no words). Adds a nullable column, rewrites no row |
| `0098_message_waited` | One more event kind, `message_waited`: what became of a message that waited in a chat of a shared project. The check on `events.kind` is rebuilt as 0085 did. `projects.closing`: the project is being deleted. `threads_projects_idx`: the threads of projects, a partial index. Rewrites no row |
| `0099_project_proposal` | kind `project_proposal`: a suggestion of the line of a shared project, whole in its event ([chats](../../../../docs/api/shared-projects-v1/line.md)) |
| `0100_project_learning` | `projects.learning`: whether runs may add to the memory of a shared project. True by default; rewrites no row |
| `0102_project_agents` | `projects.agents`: the agents and teams the project's people may use, each as its id, its kind, who added it and when. No name and no instructions. A constant default, rewrites no row |
| `0103_project_standing` | `projects.standing`: the limit that stopped a run of the project last, and until when that is shown. A nullable column, rewrites no row |
| `0091_signup_proofs` | `signup_proofs`: whom the operator's hook allowed a first run (`signup.mode: verify`). No refusal is kept. `PgSignupProofs` implements `SignupProofs` (`src/signup_proofs.rs`). A new table, no change to another |
