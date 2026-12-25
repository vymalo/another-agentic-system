# The sign-up hook answer

Part of [the sign-up hook](../signup-hook.md).

Only HTTP 200 counts. The body is one of these, at most 4096 bytes:

```json
{"decision":"allow"}
{"decision":"deny","reason":"duplicate_identity"}
```

`reason` is optional: 1 to 64 characters of `a-z`, `0-9`, `_`, `-` and `.`. An unknown member, an unknown decision or a bad reason is a failure, not a deny. So is any other status, including a redirect and a 403.

| Status | Code | When |
|---|---|---|
| 403 | `signup_denied` | The hook said `deny` to a sign-up. |
| 403 | `verification_required` | The hook said `deny` to a first run. |
| 503 | `signup_hook_unavailable` | Timeout, unreachable, another status or an invalid answer. `Retry-After: 5`. |

## What the client will not do

It calls the configured URL only and follows no redirect. It speaks `https` only, reads no proxy from the environment, keeps no connection, and reads at most 4096 bytes. It never logs the address, URL or secret.

## Rotate the secret

Make your hook accept both secrets, change the orchestrator's, restart it, then drop the old one. A request signed with the wrong secret fails the signature and is a 503 for the person until both sides agree.
