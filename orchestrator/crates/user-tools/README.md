# orch-user-tools

The logic of people's own MCP servers. It holds the types of an add and an edit and the checks on what a person types. It also holds the
writes around the credential broker, the OAuth authorization flow and `UserToolRefusal`. It also holds `ToolServerInfo`, the
deployment's list of servers a person may attach. It moved out of [`orch-app`](../app/README.md) with no change of
behaviour. `orch-app` re-exports every public item, so `orch_app::AddUserToolServer` and the other paths still work.

## Where it sits

Depends on [`orch-core`](../core/README.md), [`orch-ports`](../ports/README.md) and [`orch-cell`](../cell/README.md),
and on nothing of `orch-app`. `UserToolService` runs the logic over a `UserToolHost`. `orch-app` implements that trait
for `App<P>` in `src/user_tools.rs`.

## The host trait

`UserToolHost` asks the application for five things:

| Method | What it gives |
|---|---|
| `user_tools()` | The `UserToolPorts` bundle: definitions, broker, pending authorizations, egress guard, mode |
| `now()` | The application's clock |
| `new_token_bytes()` | 16 random bytes for a new server id |
| `oauth_redirect()` | The OAuth callback address, if the deployment has one |
| `authorize_locks()` | The table that allows one authorization of a server at a time |

No driver type is in the trait. The application decides who holds `tools.user.add` and passes a `Person`. Every answer
is a `UserToolError`; `orch-app` maps it to `AppError` and keeps the error class.

## API at a glance

`UserToolService` has `list_own_tool_servers`, `check_own_attach`, `owns_user_tool_server`, `add_user_tool_server`,
`edit_user_tool_server`, `delete_user_tool_server`, `authorize_user_tool_server` and
`finish_user_tool_authorization`. `delete_user_tool_server` takes an optional `ServerRevision`: a server at another
revision is `StaleRevision` and nothing is deleted. The store's `delete` takes the revision too, a compare-and-delete in one step. The crate docs give the order of writes around the broker.

## Tests

Two unit tests cover `AuthorizeLocks`. The tests of the flows run over a real `App` on the memory ports, in
`orch-app`: `tests/user_tools.rs`, `user_tools_attach.rs` and `user_tools_oauth.rs`. Run
`cargo test -p orch-user-tools -p orch-app`.
