# What the sign-up gate does not stop, and its problems

Part of [the sign-up gate](../signup.md).

## What it does not stop

- **Signing up again with another e-mail.** An invitation list cannot tell that two addresses are one person; only the operator's systems can. The [verification hook](../signup-hook.md) asks them at admission. Without it, nothing stops this.
- **Proving once, then misusing it.** With `verify` an allow stands. The [kill switch](../kill-switch.md) stops a proven person.
- **Sharing a token.** It is bound to its address, so the token alone admits nobody. Inviting an address an abuser controls admits the abuser.

The per-person [kill switch](../kill-switch.md) is a separate section.

## Problems

| Status | Code | When |
|---|---|---|
| 403 | `signup_closed` | A person not admitted starts or continues a run. |
| 403 | `invitation_invalid` | Every way a redemption can fail. |
| 403 | `signup_denied` | The operator's [hook](../signup-hook.md) said no. |
| 403 | `verification_required` | With [`verify`](verify.md), the hook did not allow a first run. |
| 403 | `forbidden` | A caller without `admin` issues, lists or revokes. |
| 404 | `signup_disabled` | No `signup` section, or the mode is `verify`. |
| 409 | `too_many_invitations` | 1000 invitations are open. |
| 503 | `signup_unavailable` | The store cannot be reached. `Retry-After: 5`. |
| 503 | `signup_hook_unavailable` | The hook gave no valid answer. `Retry-After: 5`. |
