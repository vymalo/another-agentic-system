# orch-model-keys-gateway

The orchestrator's calls to the model gateway about a person's own model key. It implements the `ModelKeyGateway` port over the gateway's internal own-key routes. It also asks the gateway about a shared project's costs: see [below](#a-shared-projects-costs).

| Call | Request | Does |
|---|---|---|
| `check` | `PUT /internal/own-keys/{person}/{provider}` with the vault id and the version | Asks the gateway to read that version from the vault and list the provider's models. Never retried. |
| `forget` | `DELETE /internal/own-keys/{person}/{provider}` | Drops one key. Retried once. |
| `forget_all` | `DELETE /internal/own-keys/{person}` | Drops everything of the person. Retried once. |
| `set_cap` | `PUT /internal/own-keys/{person}/{provider}/cap` | Sets or clears the day's cap. Retried once. |
| `status` | `GET /internal/own-keys/{person}` | What the gateway holds: the state and the last use of each key. |
| `served` | `GET /internal/own-keys/{person}/served?month=YYYY-MM` | The tokens served on the person's key, per model name. |

No type here holds a key: the key is in the vault, and the gateway reads it there. A call with a body is signed on the compact signed wire with the orchestrator's own leaf. A call with no body carries a `Request-Signature`. A process with no valid leaf sends nothing.

The address is `http` or `https`. This is the rule of the orchestrator's connection to the model gateway for a model call. The internal API carries no key and every call is signed. The network policy limits the port to the orchestrator. No error holds a URL, a body or the gateway's words: each failure is `Check(auth | quota | unreachable)` or `Unavailable`.

## A shared project's costs

`HttpProjectPayer` implements the `ProjectPayer` port over the same internal API, with the same signature.

| Call | Request | Does |
|---|---|---|
| `keep` | `PUT /internal/projects/{project}/pledge` with the statement and the owner | Has the gateway check the owner's pledge. 400 and 422 are `Refused`, 409 is `Stale`. Retried once. |
| `usage` | `GET /internal/projects/{project}/usage?ownerSubject=&currency=&month=YYYY-MM` | What each person used in a month, in millionths. Retried once. |

Any other answer is `Unavailable`. A test serves these routes and runs the port's conformance cases over HTTP.

## Golden files

The golden files in `tests/golden` are the gateway's own, one per route and answer. The gateway's repository holds the originals. A test makes the adapter send each request and checks it against the file.
