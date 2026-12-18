# API at a glance

| Item | What |
|---|---|
| `Permission` | a closed enum of what a role may be granted (`agent.read`, `agent.invoke`, `thread.read`, `thread.write`, `thread.share`, `thread.delete`, `artifact.read`, `admin`, `tools.user.add`, and more) |
| `Resource<'a>` | what a permission is asked over: `Thread { owner }`, `SharedThread { effective }`, `Agent { id, audience }`, `Anything` |
| `Scope`, `AgentScope` | a grant's reach: a thread scope is own and nothing wider; an agent scope is all or a list of patterns |
| `RoleGrant` | the permissions a role holds, the agents they are about, an optional tier cap; `none()`, `user()`, `admin()` |
| `Policy`, `PolicyError` | role name to `RoleGrant`, the default role; `new`, `with_canonical_agents`, `deny_all()`, `access(&who)`, `allows`, `check`. `built_in_roles()` gives `user` and `admin` |
| `Access<'p>` | a person's grants, the union over their roles. `allows` and `check` make a check; `check_scope` asks the roles' half only, for an agent known by id (for a cloud agent's id, the permission alone) |
| `Denied` | `Permission` (403), `OutOfScope` and `Audience` (404): told apart so an existence never leaks |
| `Requester` | the seam: `user()`, `roles()`, `edge_client()`, `key_scopes()`; for `Principal` and `UserId` |

Next: [API keys and cloud agents](keys.md).
