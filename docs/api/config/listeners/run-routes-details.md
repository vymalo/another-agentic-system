# The run routes: account ids, run ids, refusals

`accountId` is the person's `UserId` under the identity provider's **`sub`** ([ADR 0108](../../../architecture/09-architecture-decisions.md)): the claim trimmed and lower-cased, from the alphabet `[A-Za-z0-9._:/-]{1,128}`, **never an e-mail address**. A deployment on `auth.jwt.userClaim: email` is answered `422 account_not_opaque` and cannot run the meter. The id is the same in the lease and in the meter's answer. It is in no log line, refusal, error or message to an agent.

The `{run}` is adam's A2A task id. A run pod carries it as the annotation `adam.vymalo.com/run-id` (its label `adam.vymalo.com/run` is a 12-hex hash the broker does not accept). The meter asks `GET /internal/runs/{run}/account`. A run that **ended** is still answered for 24 hours. A pod lives up to 900 s idle after its job, and the meter backfills up to 24 hours. The binding is kept as a tombstone no lease reads, swept by the next end after that.
