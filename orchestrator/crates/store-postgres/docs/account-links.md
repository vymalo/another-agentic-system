# Account links (`0057_account_links`)

`PgAccountLinks` (`src/account_links.rs`, ADR 0064) implements `AccountLinks`. `tests/account_links.rs` has this adapter's cases; `tests/conformance.rs` runs `account_links_conformance!`.

- Row: `owner`, provider, account id, login, state (`linked` or `needs_relink`), two times. No token: tokens are sealed in the secret store.
- `PRIMARY KEY (owner, provider)` gives one link per person and provider.
- `UNIQUE (provider, external_id)` gives one account to one person. A second person fails the constraint, read as `AccountTaken`; of many who link one account at once, one wins.
- `put` is one `INSERT … ON CONFLICT (owner, provider) DO UPDATE`. `mark_needs_relink` is one `UPDATE` naming owner, provider, account and state `linked`.
- The id is stored as the signed number with the same bits. No foreign key to `threads`: deleting a thread leaves a link alone.
- A write waits two seconds for a lock (`ACCOUNT_LINKS_LOCK_TIMEOUT`).
