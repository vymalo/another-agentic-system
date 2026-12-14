# The sign-up gate

An operator can make a deployment invite-only. Off by default: without a `signup` section nothing changes.

The identity provider still owns sign-up and sign-in. This gate sits after it. It decides whether a person who is signed in may start a thread, send a message or fork one.

## Turn it on

```yaml
signup: {}          # invite_only, invitations last 14 days
```

| Key | Meaning | Default |
|---|---|---|
| `signup.mode` | `invite_only`, the only value | `invite_only` |
| `signup.inviteDays` | Days an invitation can be redeemed, 1 to 90 | `14` |
| `signup.hook` | The operator's [verification hook](signup-hook.md), off unless written | none |

The file is refused (exit 78) when people are named by the provider's `sub` or by the edge. An invitation is for an e-mail address, and a person's key must be that address to redeem it.

**Before you turn it on, invite the people who use the deployment today.** The gate does not admit existing people by itself. Anyone whose roles hold `admin` passes without an invitation.

## What the gate refuses

A person gets 403 `signup_closed` when they start a thread, send a message, answer or fork. That holds for anyone who has not redeemed an invitation and whose roles lack `admin`. The check runs before anything is written and before any agent is asked. It reads the person's key from the authenticated credential, so no header or body of the request changes it. Reading the person's own data and redeeming an invitation are not refused.

A store that cannot answer refuses the person too (503 `signup_unavailable`). The gate never lets someone through because it could not look.

## Invitations

| Procedure | Who | Does |
|---|---|---|
| `createInvitation` | `admin` | Invites one e-mail address and answers 201 with the token, **once**. |
| `listInvitations` | `admin` | The newest 500 invitations with their `state`: `open`, `redeemed`, `revoked` or `expired`. |
| `revokeInvitation` | `admin` | Ends an invitation and the admission it gave. The row stays, with who revoked it and when. |
| `redeemInvitation` | any signed-in person | Admits the caller when the token is good and the invitation is for their key. Answers 204. |

The token is `inv_`, 32 hexadecimal characters, `.` and 43 characters of base64url: 80 characters in all, with 256 random bits. The orchestrator sends no mail. The operator hands the token to the invitee.

- **Kept as a digest.** Only the SHA-256 of the token is stored. The token is in the one answer of `createInvitation` and nowhere else.
- **Single use.** Of any number of calls at once, one redeems it.
- **Expiring.** After `signup.inviteDays` days it is of no use.
- **For one person.** The caller's key must be the invitation's address, and the token must match. A leaked token is useless to anyone else.
- **Constant time.** The digest is compared in constant time, and an unknown id costs the same comparison.
- **One answer for every failure.** A wrong, spent, expired, revoked or another person's token is 403 `invitation_invalid`.
- **Recorded.** Each invitation keeps who issued it and when, when it was redeemed, and who revoked it and when. An erased account deletes the invitations that name the person.

At most 1000 invitations are open at a time (409 `too_many_invitations`).

## What it does not stop

- **A person who signs up again with another e-mail.** An invitation list cannot tell that two addresses are one person. Only the operator's own systems can check that. The [verification hook](signup-hook.md) asks them when a person is admitted. Without it, nothing stops this.
- **Sharing a token.** An invitation is bound to its address, so the token alone admits nobody. An operator who invites an address an abuser controls admits the abuser.

The per-person [kill switch](kill-switch.md) is a separate section. Mining detection is another change.

## Problems

| Status | Code | When |
|---|---|---|
| 403 | `signup_closed` | A person who was not admitted starts or continues a run. |
| 403 | `invitation_invalid` | Every way a redemption can fail. |
| 403 | `signup_denied` | The operator's [hook](signup-hook.md) said no. |
| 403 | `forbidden` | A caller without `admin` issues, lists or revokes. |
| 404 | `signup_disabled` | The deployment has no `signup` section. |
| 409 | `too_many_invitations` | 1000 invitations are open. |
| 503 | `signup_unavailable` | The store cannot be reached. `Retry-After: 5`. |
| 503 | `signup_hook_unavailable` | The hook gave no valid answer. `Retry-After: 5`. |

The procedures are in [`chat.cstack`](../../orchestrator/schema/chat/signup.cstack) and listed in [the reference](reference.md).
