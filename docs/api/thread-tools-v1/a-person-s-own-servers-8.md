# A2A extension: thread tools (v1): A person's own servers, part 8

Part 8 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

| Situation | `tools/list` | The agent gets from `tools/call` | Step | The definition |
|---|---|---|---|---|
| The credential ended, was never given, or the server is not `connected` (`NeedsReauth` from the broker, state `added`, `needs_reauth` or `revoked`) | left out | `isError`: "the MCP server needs the person to sign in again" | `failed`, `detail` the same | state becomes `needs_reauth` when the broker said so |
| The server answers **401**, or **403 with a `WWW-Authenticate` challenge** (`insufficient_scope`, a step-up), to a server of a kind that holds a credential | left out | `isError`: the same sentence | `failed` | state becomes `needs_reauth` (a definition changed since is left as it is) |
| The server answers **403 with no challenge**, or **401 to a server added with no credential** (kind `none`) | left out | `isError`: "the MCP server '<name>' refused the call; the call did not run", or "... wants credentials and was added with none; ..." | `failed` | **unchanged**: no sign-in of the person's would change it |

Next: [part 9](a-person-s-own-servers-9.md).
