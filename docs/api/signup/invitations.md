# Sign-up invitations

Part of [the sign-up gate](../signup.md).

| Procedure | Who | Does |
|---|---|---|
| `createInvitation` | `admin` | Invites one e-mail address; 201 with the token, **once**. |
| `listInvitations` | `admin` | The newest 500, with `state`: `open`, `redeemed`, `revoked` or `expired`. |
| `revokeInvitation` | `admin` | Ends an invitation and the admission it gave. The row stays, with who revoked it and when. |
| `redeemInvitation` | any signed-in person | Admits the caller when the token is good and the invitation is for their key. 204. |

The token is `inv_`, 32 hex characters, `.` and 43 base64url characters: 80 in all, 256 random bits. The orchestrator sends no mail; the operator hands the token over.

- **Digest only.** Only the SHA-256 is stored; the token is in the one answer of `createInvitation`.
- **Single use.** Of any number of concurrent calls, one redeems it.
- **Expiring.** Useless after `signup.inviteDays` days.
- **For one person.** The caller's key must be the invitation's address, so a leaked token is useless to others.
- **Constant time.** The digest is compared in constant time; an unknown id costs the same.
- **One answer.** A wrong, spent, expired, revoked or another person's token is 403 `invitation_invalid`.
- **Recorded.** Who issued, when redeemed, who revoked and when. An erased account deletes the invitations that name the person.

At most 1000 invitations are open (409 `too_many_invitations`). The procedures are in [`chat.cstack`](../../../orchestrator/schema/chat/signup.cstack) and [the reference](../reference.md).
