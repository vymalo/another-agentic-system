# account: what an erase does

Each step is the path of its own record and can be repeated.

0. Every schedule of the person is **stopped** first (`stoppedReason: "person_erased"`), before anything is revoked or erased. A firing that read its schedule earlier loses its claim and makes no thread. If the store cannot stop them, the erase stops with nothing erased ([stopping](../../schedules-v1/stopping.md)).
1. The link to GitHub is revoked at GitHub and removed.
2. Each of the person's own tool servers is revoked at the credential broker and deleted.
3. Each schedule is deleted at the agent that keeps it, then here.
4. The threads go in batches of about 100, each in one transaction with what hangs on it. A thread, its edits and its child sessions are always in one batch, so a thread goes whole or not at all. Their files follow.
5. These go: files, the prompts with their shares, the saved teams, the devices and settings, the API keys and the roles last seen (`auth.followRoles`).
6. The usage counts are kept under the pseudonym until `keepDays` have passed.
