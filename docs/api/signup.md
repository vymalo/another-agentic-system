# The sign-up gate

An operator can make a deployment invite-only, or keep sign-up open and ask for a [proof before a first run](signup/verify.md). Off by default: without a `signup` section nothing changes. The identity provider still owns sign-up and sign-in. This page is about `invite_only`: the gate decides whether a signed-in person may start a thread, send a message or fork one.

## Turn it on

```yaml
signup: {}          # invite_only, invitations last 14 days
```

| Key | Meaning | Default |
|---|---|---|
| `signup.mode` | `invite_only` or [`verify`](signup/verify.md) | `invite_only` |
| `signup.inviteDays` | Days an invitation can be redeemed, 1 to 90 | `14` |
| `signup.hook` | The operator's [verification hook](signup-hook.md) | none |

With `invite_only` the file is refused (exit 78) when people are named by the provider's `sub` or by the edge. An invitation is for an e-mail address, and the person's key must be that address.

**Before you turn it on, invite the people who use the deployment today.** Anyone whose roles hold `admin` passes without an invitation.

## What the gate refuses

403 `signup_closed` when a person who has not redeemed an invitation, and lacks `admin`, starts a thread, sends, answers or forks. The check runs before any write and before any agent is asked. It reads the key from the authenticated credential, so nothing in the request changes it. Reading one's own data and redeeming are not refused. A store that cannot answer refuses too (503 `signup_unavailable`): the gate fails closed.

## Parts

- [Invitations](signup/invitations.md): the procedures, the token and its guarantees.
- [A proof before a first run](signup/verify.md): the mode `verify`.
- [Limits and problems](signup/problems.md): what the gate does not stop, and every status.
