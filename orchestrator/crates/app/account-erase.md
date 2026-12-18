# Erasing an account (ADR 0098)

`AppConfig.account_erase` (`AccountEraseSettings`) holds the keep time, the identity note and the pseudonym key. `App::erase_account` checks the permission `account.delete`, the account (another's is a `NotFound`) and the confirmation. It refuses a person the kill switch blocks (403 `person_blocked`) and, after that, while a thread works (`AccountRefusal::Busy`). Then it erases in a fixed order:

1. The GitHub link is revoked at GitHub.
2. The person's tool servers at the broker and their schedules at the agents.
3. Threads, in batches of about 100, edits and children together.
4. Files, prompts, saved teams, devices and settings.
5. Usage is kept under a pseudonym.

Every step can repeat. A second call is a `NotFound`. Test: `tests/account.rs`.
