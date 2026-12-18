# Proofs that the checks are not vacuous

Part of the [S9 scenario](../README.md), run 2026-11-25. Each was restored from the manifests afterwards, and the full run passes again.

- Removing the `x-account-id` `ok_response` header from the live `AuthConfig` makes the first case fail with `got [acct-client-DO-NOT-PASS]`.
- Switching authentication back to `anonymous` makes the identity control fail with `HTTP 200` and a new journal entry.
- With the `EnvoyExtensionPolicy` deleted, a zero-balance run is `200` and the journal grows: the check, not something else, refuses it.
- With `acct-run-1` set to `0` in the ledger's ConfigMap, the funded first case fails with `HTTP 402 {"error":"model_locked"}` and an unmoved journal.
- The Authorino-only experiment: `response.unauthorized.code: 402` on the live `AuthConfig` (removed afterwards) turned a missing run id and an expired lease into `402` too.
