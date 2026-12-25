# orch-authz

Roles, permissions and one question: may this person do this to that (ADR 0033, 0039, 0040, 0045). **Pure**: no I/O, clock, async or ports. It moved out of [`orch-app`](../app/README.md) with no change of behaviour; `orch-app` re-exports every public type, so `orch_app::Policy` and the old paths still compile.

Depends on [`orch-core`](../core/README.md) (`AccessTier`, `NetworkTier`, `AgentId`, `UserId`, `Visibility`), [`orch-ports`](../ports/README.md) (`AgentAudience`, `Principal`, `Role`) and `thiserror`. Used by `orch-app` (which turns a refusal into an `AppError`) and by the surfaces and binary that build a `Policy` from the configuration. Fail closed: a role the policy does not name grants nothing.

See: [API at a glance](docs/api.md).
