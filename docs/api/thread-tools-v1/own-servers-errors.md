# Thread tools: when a call to a person's server fails

Part of [a person's own servers](a-person-s-own-servers.md).

Every failed call is a `failed` step. No sentence holds a URL, address, rule or secret. More: [busy, unreachable or unavailable](own-servers-errors-guard.md).

| Situation | `tools/list` | The agent gets | The definition |
|---|---|---|---|
| The credential ended or was never given, or the server is not `connected` (`NeedsReauth` from the broker; state `added`, `needs_reauth`, `revoked`) | Left out | `isError`: "the MCP server needs the person to sign in again" | `needs_reauth` when the broker said so |
| The server answers 401, or 403 with a `WWW-Authenticate` challenge (`insufficient_scope`, a step-up), and the kind holds a credential | Left out | The same sentence | `needs_reauth` (a changed definition is left) |
| 403 with no challenge, or 401 to a server added with no credential (`none`) | Left out | "the MCP server '<name>' refused the call; the call did not run", or "... wants credentials and was added with none; ..." | Unchanged: no sign-in would change it |
| Deleted between read and lease: "... is no longer there"; detached, not the owner's, feature off or no client: not listed, `-32602`, no step | | | |
| Anything else (unreachable, timeout, JSON-RPC error, `isError`, over 256 KiB, a dropped call) | | As [relayed calls](relay-errors.md) | |

More: [what a server says](own-servers-redaction.md).
