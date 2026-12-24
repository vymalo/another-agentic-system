# Ports built

All green on their suites, none skipped. Each store mirrors its Postgres twin in `store-postgres/src/`.

| Port | Notes |
|---|---|
| `ThreadStore` (45 methods) | `thread_store_conformance!`. The thread's default model and effort (ADR 0086) is `threads.pick`. `admit_commit` counts and commits in one immediate transaction |
| `UsageLedger` (ADR 0065) | `usage_ledger_conformance!` with a `forget` hook |
| `ThreadSearch` (ADR 0068) | `thread_search_conformance!` with `forget` and `age` hooks |
| `PromptStore` (ADR 0070) | one transaction per write; one revision counter; audience matched with `json_each` |
| `TeamPresetStore` (ADR 0074) | owner predicate on every statement; limit of fifty |
| `UserToolServerStore` (ADR 0046) | the limit of eight and a revision's compare and swap are each one transaction |
| `Wakeup` | `SqliteWakeup`: in-process broadcast channels (no `LISTEN`/`NOTIFY`) |
| `AccountLinks` (ADR 0064) | no token; refuses an empty owner, unknown provider or state, a bad login (empty, over 100 characters, control character); `UNIQUE (provider, external_id)` |
| `PendingAuthorizations` (ADR 0046) | `take` is one `DELETE … RETURNING`; `put` replaces the target's row; the state is stored as its SHA-256 |
| `NotificationStore` | limit of ten devices; keyed digest, no address |
| `ApiKeys`, `PersonRoles` | digest and last four characters, never a key; roles: one row per person |
| `TeamBindingStore`, `CloudAgentStore`, `CloudAgentSharing`, `PersonBlocks`, `ProfileAssignments` | the person's cloud-agent lock is a process mutex, since the lock file admits one process |
