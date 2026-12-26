# Every key: account

*Built 2026-12-12* ([ADR 0098](../../../architecture/09-architecture-decisions.md)). What deleting an account does. Optional: **without it nobody can delete an account** and `deleteAccount` answers 404. A person who deletes their account erases everything of theirs. That is threads with files and share links, their cloud agents, their own tool servers, schedules, prompts, saved teams and devices. It is also their link to GitHub, their memory notes and grants, and their own skills. An erase removes most rows of a section that is off now. [Some stay](../../../../orchestrator/crates/app/account-erase.md#when-a-feature-is-off), such as kill-switch blocks. The orchestrator keeps only counts of their usage, without a name, for a set time. Nothing keeps that the person was erased.

| Key | Type, default |
|---|---|
| `account.erase.keepDays` | 1 to 36500, `90`; how many days the counts stay. `0` is not a value, and no word means "for ever" |
| `account.erase.identityNote` | text of at most 500 characters, no control character; empty. Where the operator says a person deletes their account at the identity provider. The answer and the web's dialog show it |
| `account.erase.pseudonymKeyEnv` | the name of an environment variable holding a key of at least 32 characters. Required with `account.erase`; the process does not start without it (exit 78) |
