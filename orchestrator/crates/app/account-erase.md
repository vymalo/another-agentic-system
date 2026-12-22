# Erasing an account (ADR 0098)

`AppConfig.account_erase` (`AccountEraseSettings`) holds the keep time, the identity note and the pseudonym key. `App::erase_account` checks the permission `account.delete`, the account (another's is a `NotFound`) and the confirmation. It refuses a person the kill switch blocks (403 `person_blocked`) and, after that, while a thread works (`AccountRefusal::Busy`). Then it erases in a fixed order:

1. The GitHub link is revoked at GitHub.
2. The person's tool servers at the broker and their schedules at the agents.
3. Threads, in batches of about 100, edits and children together.
4. Files, prompts, saved teams, devices and settings.
5. Usage is kept under a pseudonym.

Every step can repeat. A second call is a `NotFound`. Test: `tests/account.rs`.

## When a feature is off

`AppConfig.erase_stores` (`EraseStores`) clears these even when their section is absent: memory notes and grants, sign-up invitations, limit profiles and seen roles. API keys are always built. Prompts, saved teams, answer reports and device rows are in the thread store and always go. Test: `bin/orchestrator/src/boot/role_tests.rs`.

These stay:

- With the kill switch off: the person's blocks. A standing block must hold when the switch is on again. Lifted blocks stay too.

These also stay, because removing them needs a service that is not configured:

- Without `links`: the link rows, the sealed tokens and the grant at GitHub.
- Without `userToolServers`: the server definitions, pending authorizations and their credentials.
- Without `push`: the sealed device addresses. Their rows go, so nothing names them any more.
- Without own model keys: the key rows and trail, and the keys in the vault and gateway.
- Without an artifact store: the objects in the old store.
