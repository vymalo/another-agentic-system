# orch-authz

Roles, permissions and one question: may this person do this to that
(ADR 0033, ADR 0039, ADR 0040, ADR 0045). **Pure**: no I/O, no clock, no async, no ports. It moved out of
[`orch-app`](../app/README.md) (`authz.rs`) with no change of behaviour; `orch-app` re-exports every public type, so
`orch_app::Policy` and the other old paths still compile.

## Where it sits

Depends on [`orch-core`](../core/README.md) (`AccessTier`, `AgentId`, `UserId`, `Visibility`) and
[`orch-ports`](../ports/README.md) (`AgentAudience`, `Principal`, `Role`), and `thiserror`, and on nothing else. Used by `orch-app`,
which turns a refusal into an `AppError`, and by the surfaces and the binary that build a `Policy` from the
configuration. Fail closed: a role the policy does not name grants nothing.

## API at a glance

| Item | What |
|---|---|
| `Permission` | what a role may be granted (`agent.read`, `agent.invoke`, `thread.read`, `thread.write`, `thread.share`, `thread.delete`, `artifact.read`, `admin`, `tools.user.add`, and the rest); a closed enum |
| `Resource<'a>` | what a permission is asked over: `Thread { owner }`, `SharedThread { effective }`, `Agent { id, audience }`, `Anything` |
| `Scope`, `AgentScope` | the reach of a grant; a thread scope is own and nothing wider, an agent scope is all or a list of patterns |
| `RoleGrant` | the permissions a role holds, the agents they are about, and an optional tier cap; `none()`, `user()`, `admin()` |
| `Policy`, `PolicyError` | role name to `RoleGrant`, the default role; `new`, `with_canonical_agents`, `deny_all()`, `access(&who)`, `allows`, `check` |
| `built_in_roles()` | the built-in `user` and `admin` grants |
| `Access<'p>` | a person's grants, the union over their roles; `Access::allows` and `Access::check` are where a check is made; `check_scope` asks the roles' half only, for an agent known by its id; for a cloud agent's id it asks the permission alone |
| `Denied` | `Permission` (403), `OutOfScope` and `Audience` (404): told apart so that an existence never leaks |
| `Requester` | the seam: `user()`, `roles()`, `edge_client()`, `key_scopes()`; implemented for `Principal` and `UserId` |

An API key (ADR 0083) is a `Principal` with `key_scopes`. `Policy::access` cuts its roles to those scopes, and `Permission::barred_for_a_key` (`apikey.create`, `account.delete`, `tools.user.add`) is never in the cut. `Access::is_api_key` says it.

## A person's own cloud agent (ADR 0131, amendment 12)

Its audience is `AgentAudience::Owner`. `meets_audience` lets in the person whose owner key it names, and no one else.
An administrator who is not the owner is not let in. A role's `agents` list is not asked for such an agent.
Any role that holds `agent.read` or `agent.invoke` is enough. The audience keeps the agent to its owner.

## Tests

`cargo test -p orch-authz --locked`: the unit tests in `src/tests.rs` (grants, scopes, audience, shared threads,
the built-in roles) and a property test of the fail-closed rule. `cargo tree -p orch-authz -e normal`
shows the two workspace crates and nothing of an I/O stack.
