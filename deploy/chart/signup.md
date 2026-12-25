# The sign-up gate in the chart

`orchestrator.signup` renders `signup` of the orchestrator's configuration ([what the gate does](../../docs/api/signup.md)). Off by default: no such key, and nobody is held back.

| Value | Renders |
|---|---|
| `mode` | `verify` (the default here) or `invite_only` |
| `inviteDays` | `inviteDays`, 1 to 90. `null` is not written |
| `hook.url` | `hook.url`, an `https` URL. `verify` needs it |
| `hook.secretProperty` | `hook.secret`, a file. At least 32 bytes, and the service behind the URL has the same value |
| `hook.timeoutMs` | `hook.timeoutMs`, 100 to 10000. `null` is not written |

The render stops for `invite_only` with `auth.userClaim: sub` or with the edge. An invitation is for an e-mail address.

## Before you turn `verify` on

1. Add the property to the AWS secret. An ExternalSecret that asks for a missing property stops the whole Secret from syncing.
2. State `sandbox: { environment: none }` in `agents` for each chat agent whose card says nothing. Without it, new people need the proof to chat too.
3. Check that the image knows [the mode `verify`](../../docs/api/signup/verify.md). An older image exits with 78.

Layer `tests/signup.values.yaml` to try it.
