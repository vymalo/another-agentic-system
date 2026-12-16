# The orchestrator's configuration file: account

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `account`

*Built 2026-12-12 ([ADR 0098](../../architecture/09-architecture-decisions.md), the first part of slices E3 and E4).* What deleting an account does. The section is optional. **Without it nobody can delete an account.** The procedure `deleteAccount` then answers 404.

A person who deletes their account erases everything of theirs. That is their threads with the files and the share links. It is also their own tool servers, schedules, prompts, saved teams, devices and their link to GitHub. The orchestrator keeps only counts of their usage, without a name, for a set time. Nothing keeps that the person was erased.

| Key | Type, default | When |
|---|---|---|
| `account.erase.keepDays` | 1 to 36500, `90`. How many days the counts stay. `0` is not a value, and no word means "for ever" | now |
| `account.erase.identityNote` | text of at most 500 characters, none a control character; empty. Where the operator says a person deletes their account at the identity provider. The answer and the web's dialog show it | now |
| `account.erase.pseudonymKeyEnv` | the name of an environment variable that holds a key of at least 32 characters. Required with `account.erase`. The process does not start without it (exit 78) | now |

The counts are the rows of the usage ledger of [ADR 0065](../../architecture/09-architecture-decisions.md) that belong to no thread. Erasing the account replaces the person's key on them by a pseudonym: a keyed hash (HMAC-SHA256) of the key under the variable `pseudonymKeyEnv` names. The pseudonym is not the key and cannot be turned back into it without that secret. The rows hold no thread id and no content.

The usage sweep removes the rows once `keepDays` have passed. `usage.retentionMonths` still applies to them, and the shorter period wins. Changing the variable does not change the pseudonyms already made. The rows they name go at the end of `keepDays`.

A person needs the permission [`account.delete`](roles-and-permissions.md#roles-and-permissions). **No role holds it by default**, and the chart does not grant it. A deployment lists it for the roles it chooses.

```yaml
account:
  erase:
    keepDays: 90
    identityNote: Delete your account at https://id.example.com/account.
    pseudonymKeyEnv: ACCOUNT_PSEUDONYM_KEY
```

#### The procedure

The account is erased by a [CrateStack procedure](../chat-rpc.md), not by REST (the owner's decision of 2026-12-12). The REST path below is the handler behind it.

| Procedure | Handler | Needs | Does |
|---|---|---|---|
| `deleteAccount` | `DELETE /api/accounts/{account}?confirm=` | `account.delete`, and the person's own key | Erases the account. Answers `{status, threadsErased, filesPending, keptUntil?, notErased, identityNote?}` |

`account` is the person's key, as `getMe` answers it in `user`. `confirm` is the same key again. The order of the checks is the order of this list.

1. A role that lacks `account.delete` gets 403 `forbidden`, whatever account it names.
2. A deployment without the section, and every account that is not the caller's, get 404. An administrator gets the same 404. It is the answer for "no such account" and "not yours" ([ADR 0039](../../architecture/09-architecture-decisions.md)).
3. A `confirm` that is not the key gets 400 `confirmation_mismatch`. Nothing was touched.
4. A person with a standing block of [the kill switch](../kill-switch.md) gets 403 `person_blocked`. Nothing was touched. The erase works after the lift. An administrator is never blocked.
5. A thread of the person that is queued, working or verifying, or has a running ask, gets 409 `account_busy`. The message says how many threads work. Stop them, wait for them to end, and ask again.

Then the erase goes in this order. Each step is the path of its own record, and each can be repeated.

0. Every schedule of the person is **stopped** first (`stoppedReason: "person_erased"`), before anything is revoked or erased. A firing that read its schedule earlier loses its claim and makes no thread. If the store cannot stop them, the erase stops with nothing erased. See [stopping](../schedules-v1/stopping.md#the-erase-of-an-account).
1. The link to GitHub is revoked at GitHub and removed.
2. Each of the person's own tool servers is revoked at the credential broker and deleted.
3. Each schedule is deleted at the agent that keeps it, and then here.
4. The threads go in batches of about 100, each batch in one transaction with what hangs on it. A thread, its edits and its child sessions are always in the same batch, so a thread goes whole or not at all. Their files follow.
5. The files of the account, the prompts with their shares, the saved teams, and the devices and settings go. The person's API keys go with them, and so do the roles last seen for the person (`auth.followRoles`).
6. The counts of the usage are kept under the pseudonym until `keepDays` have passed.

If a call stops part-way, the batches already erased stay erased, and the next call finds the rest. GitHub, the broker or an agent that cannot be reached gives 503, before any thread is erased. What was revoked stays revoked, and the person asks again. Schedules already stopped in step 0 stay `stopped`; the next call deletes them. A second call, with nothing left, is a 404.

`notErased` names what no call of this system can erase. These are closed words. `backups` stay until the operator's retention ends. `agent_store` is the agent's own store of its context. `model_provider` is the provider that saw the conversations. `identity_provider` is the account there, which the operator holds.

The key is in no log line. The request log writes the path and the query of this route as `…`. The orchestrator counts erased accounts in `accounts_erased_total` and names nobody.

#### The web and the end-to-end scenario

The web offers **Delete my account** in the account menu, only to a person whose roles hold `account.delete`, as `getMe` lists it. The dialog says that the erase cannot be undone and asks the person to type their key again. It shows `confirmation_mismatch` and `account_busy` in words. When the erase goes through, it lists what was erased and what was not, shows `identityNote`, and signs the person out. The key is shown only to the person who owns it, and nothing the person typed outlives the dialog.

`dev/account-e2e.sh` runs the whole erase against the stack on its mocks. It checks the volume, the database, the other person's data, the refusals and the log. The stack has no GitHub authorisation server, so the revoke of the link is covered by the tests of `orchestrator/crates/app/tests/account.rs` and not by that script.

A person's memory notes and grants ([memory](../memory-v1.md)) are erased with the account, when the deployment keeps memory (`memory` is configured). The other person's notes are never touched.
