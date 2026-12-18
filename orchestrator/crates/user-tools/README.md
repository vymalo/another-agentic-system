# orch-user-tools

The logic of people's own MCP servers. It holds the types of an add and an edit, the checks on what a person types, and the writes around the credential broker. It also holds the OAuth authorization flow, `UserToolRefusal` and `ToolServerInfo` (the deployment's list of servers a person may attach). It moved out of [`orch-app`](../app/README.md) with no change of behaviour. `orch-app` re-exports every public item (`orch_app::AddUserToolServer` and the rest).

Depends on [`orch-core`](../core/README.md), [`orch-ports`](../ports/README.md) and [`orch-cell`](../cell/README.md), nothing of `orch-app`. `UserToolService` runs the logic over a `UserToolHost`, which `orch-app` implements for `App<P>` in `src/user_tools.rs`. The application decides who holds `tools.user.add` and passes a `Person`. Every answer is a `UserToolError`, mapped to `AppError` keeping the class. The crate docs give the order of writes around the broker.

See: [The host trait and API](docs/host.md).
