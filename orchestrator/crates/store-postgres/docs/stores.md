# Stores over their own tables

Every table keyed by a person names the column `owner`, so `orch_owner_move()` moves it. Statements bind values and name the owner.

| Migration, table | Adapter and rules |
|---|---|
| `0061_api_keys`, `0067`, `0075` | `PgApiKeys` (ADR 0083): SHA-256 digest and last four characters, never the key. `insert` takes the person's advisory lock, deletes expired keys, counts, inserts, so the cap holds. `0067` adds `roles`, `last_used_at`; `0075` adds `roles_mode` (`snapshot`, `follow`) and `find_by_id` |
| `0074_person_roles` | `PgPersonRoles`: one row per person; `record` is one upsert whose `DO UPDATE` carries the condition (a different set, or a write at or before `stale_before`); of many callers with one new set exactly one writes |
| `0062_signup_invitations` | `signup_invitations`, `signup_admissions`; `PgSignupInvites` (`src/signup.rs`). A SHA-256 digest of the token, never the token. `redeem` is one statement (a conditional `UPDATE` feeding the admission `INSERT`): of many callers one wins |

Account links: [`0057`](account-links.md). More: [rate limit, cloud agents, blocks, profiles, reports](stores-more.md).
