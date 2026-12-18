# What the injector establishes

Part of [the model-credential injector](../model-injector.md).

For a request that passed the checks, `Authorization` and `x-account-id` at the model endpoint are the injector's:

- The model credential came from the broker's lease for that run.
- The account id came from the same lease.
- The call went through only after the ledger answered a positive balance for that account.

**The account id is the person's identity-provider `sub`.** It is an `AccountId` (ADR 0108): the `sub` read with `auth.jwt.userClaim: sub`, trimmed and lower-cased, from the alphabet `[A-Za-z0-9._:/-]{1,128}`. It is never an e-mail address, provider account, ledger account number or API key id (ADR 0084). A deployment keyed by e-mail gets `422 account_not_opaque` from the broker, no lease, and a `403` from the injector.

See [what it does not establish](what-it-does-not-establish.md).
