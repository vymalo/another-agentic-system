# Run-certificate refusals

Part of the run-certificate fixtures (`README.md`).

Every refusal is `application/problem+json` with a `code` member.

| File | Status | `code` | When |
|---|---|---|---|
| `error-unauthenticated.v1.json` | 401 | `unauthenticated` | no acceptable service-account token |
| `error-run-not-bound.v1.json` | 403 | `run_not_bound` | no live binding names the run, or the caller is not its agent |
| `error-lease-expired.v1.json` | 403 | `lease_expired` | the binding's time is up, and the caller is its agent |
| `error-not-signed.v1.json` | 403 | `not_signed` | the binding's path is `injected`, and the caller is its agent |
| `error-bad-csr.v1.json` | 400 | `bad_csr` | the CSR does not parse, or its key is not Ed25519 |
| `error-unavailable.v1.json` | 503 | `unavailable` | the issuing port did not answer; retry with the same CSR |

A slice that changes a status changes these files in the same change.

**The order is part of v1.** The broker checks that the caller is the binding's agent before it looks at the path and the time. So `lease_expired` and `not_signed` go only to the agent itself, and `run_not_bound` never says whether the run exists. Otherwise any accepted workload could probe for runs. A broker route test must cover the order.
