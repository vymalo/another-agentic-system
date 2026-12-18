# The orchestrator's configuration file: account (1 of 7)

[All parts](../account.md)

## Every key (continued)

### `account`

*Built 2026-12-12 ([ADR 0098](../../../architecture/09-architecture-decisions.md), the first part of slices E3 and E4).* What deleting an account does. The section is optional. **Without it nobody can delete an account.** The procedure `deleteAccount` then answers 404.

A person who deletes their account erases everything of theirs. That is their threads with the files and the share links. It is also their own tool servers, schedules, prompts, saved teams, devices and their link to GitHub. The orchestrator keeps only counts of their usage, without a name, for a set time. Nothing keeps that the person was erased.

| Key | Type, default | When |
|---|---|---|
| `account.erase.keepDays` | 1 to 36500, `90`. How many days the counts stay. `0` is not a value, and no word means "for ever" | now |
| `account.erase.identityNote` | text of at most 500 characters, none a control character; empty. Where the operator says a person deletes their account at the identity provider. The answer and the web's dialog show it | now |
| `account.erase.pseudonymKeyEnv` | the name of an environment variable that holds a key of at least 32 characters. Required with `account.erase`. The process does not start without it (exit 78) | now |
