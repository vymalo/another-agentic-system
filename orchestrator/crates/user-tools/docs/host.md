# The host trait and API

`UserToolHost` asks for:

| Method | Gives |
|---|---|
| `user_tools()` | the `UserToolPorts` bundle: definitions, broker, pending authorizations, egress guard, mode |
| `now()` | the application's clock |
| `new_token_bytes()` | 16 random bytes for a new server id |
| `oauth_redirect()` | the OAuth callback address, if any |
| `authorize_locks()` | the table that allows one authorization of a server at a time |

`UserToolService` has `list_own_tool_servers`, `check_own_attach`, `owns_user_tool_server`, `add_user_tool_server`, `edit_user_tool_server`, `delete_user_tool_server`, `authorize_user_tool_server`, `finish_user_tool_authorization`. `delete_user_tool_server` takes an optional `ServerRevision`: another revision is `StaleRevision` and nothing is deleted (the store's `delete` takes it too, a compare-and-delete in one step).

**Tests:** two unit tests on `AuthorizeLocks`; the flows run over a real `App` on the memory ports in `orch-app` (`tests/user_tools.rs`, `user_tools_attach.rs`, `user_tools_oauth.rs`). `cargo test -p orch-user-tools -p orch-app`.
