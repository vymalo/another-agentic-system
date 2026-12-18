# The orchestrator's configuration file: The internal listener (the run routes) (3 of 19)

[All parts](../the-internal-listener-the-run-routes.md)

`accountId` is the person's `UserId` under the identity provider's **`sub`** (ADR 0108; the claim **trimmed and lower-cased**, so only an identity provider whose `sub` is lower-case ASCII joins with its raw `sub`): an id of the platform's closed alphabet `[A-Za-z0-9._:/-]{1,128}` and **never an
e-mail address**, so a deployment that reads `auth.jwt.userClaim: email` is answered `422 account_not_opaque` and cannot run the meter (the configuration
refuses `server.internal.meter` there). It is the same id in the lease and in the meter's answer. The injector gets it beside the key so it can say
whose call it is (ADR 0084, amended 2026-11-24). It is in no log line, no refusal, no error and no message to an agent.
