# Run leases: the account id

`accountId` is an `orch_core::AccountId` (ADR 0108): the identity provider's `sub`, trimmed and lower-cased, `[A-Za-z0-9._:/-]{1,128}`, never an e-mail address. It tells the injector whose call it is. It is never logged, never in a refusal or error, never in a message to an agent.

The account route holds no credential, so a binding past its deadline, and an ended run within the bound, still answer (a pod may outlive the lease). A run that ended is answered to the meter only and is never leased. The meter may not lease, bind or unbind.
