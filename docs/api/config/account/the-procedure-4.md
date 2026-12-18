# The orchestrator's configuration file: account (6 of 7)

[All parts](../account.md)

If a call stops part-way, the batches already erased stay erased, and the next call finds the rest. GitHub, the broker or an agent that cannot be reached gives 503, before any thread is erased. What was revoked stays revoked, and the person asks again. Schedules already stopped in step 0 stay `stopped`; the next call deletes them. A second call, with nothing left, is a 404.

`notErased` names what no call of this system can erase. These are closed words. `backups` stay until the operator's retention ends. `agent_store` is the agent's own store of its context. `model_provider` is the provider that saw the conversations. `identity_provider` is the account there, which the operator holds.

The key is in no log line. The request log writes the path and the query of this route as `…`. The orchestrator counts erased accounts in `accounts_erased_total` and names nobody.
