# The orchestrator's configuration file: account (5 of 7)

[All parts](../account.md)

0. Every schedule of the person is **stopped** first (`stoppedReason: "person_erased"`), before anything is revoked or erased. A firing that read its schedule earlier loses its claim and makes no thread. If the store cannot stop them, the erase stops with nothing erased. See [stopping](../../schedules-v1/stopping.md#the-erase-of-an-account).
1. The link to GitHub is revoked at GitHub and removed.
2. Each of the person's own tool servers is revoked at the credential broker and deleted.
3. Each schedule is deleted at the agent that keeps it, and then here.
4. The threads go in batches of about 100, each batch in one transaction with what hangs on it. A thread, its edits and its child sessions are always in the same batch, so a thread goes whole or not at all. Their files follow.
5. The files of the account, the prompts with their shares, the saved teams, and the devices and settings go. The person's API keys go with them, and so do the roles last seen for the person (`auth.followRoles`).
6. The counts of the usage are kept under the pseudonym until `keepDays` have passed.
