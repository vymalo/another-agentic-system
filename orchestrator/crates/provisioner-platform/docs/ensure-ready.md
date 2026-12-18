# Making an agent ready

![States of an agent](states.svg)

`ensure_ready(owner, kind, account)`:

1. `GET /v1/owners/{owner}/agents/{name}`.
2. On `404`: `PUT` with `If-None-Match: *`, the kind's form plus `name`, `owner`, `account`, `suspend: false`. `201`, or `409` when another call made it first.
3. If suspended: `PUT` with `If-Match: <etag>` and the whole form, `suspend: false`. `200`; on `412` read again.
4. Poll `GET` until `ready` or `ready_timeout`. A `blocked` agent whose conditions say `NameConflict` or `CNPGNotInstalled` returns `ProvisionError::Blocked` at once.
5. Return `ProvisionedAgent`.

**Waiting.** A wait that ends before `ready` is `NotReady { last }` (transient). A `Deleting` agent is `Deleting`. `Saving`, `Degraded` and `Blocked` are polled until `ready_timeout`. `Degraded` means applied but not ready: a rollout or crash loop that returns to `ready` alone. A fresh database cluster or a referent not yet made blocks an agent that then goes `ready`.

Refused at once, as `Blocked { reason }` (a 500 `agent_blocked`, the deployment's to repair): `RuntimeReady` `False` for `NameConflict`, and `StoreReady` `False` for `CNPGNotInstalled`. Every other reason is waited for and ends at the bound as `NotReady { last: Blocked }`. They are `ClusterNotReady`, `ConfigNotFound`, `ConfigInvalid` (which also reports a referent not yet made), `ConfigNotResolved`, and an unknown or missing one. A bad token is `Refused`.
