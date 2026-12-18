# Sign-up gate

[Index](../reference.md).

Invitations for an invite-only deployment. Off unless the deployment sets `signup`; see [the gate](../signup.md).

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `createInvitation` | mutation | An operator invites an e-mail address and gets the token once. | `body`: `CreateInvitationRequest` | `CreatedInvitation` |
| `listInvitations` | query | An operator lists the invitations and where each stands. | none | `Invitations` |
| `revokeInvitation` | mutation | An operator ends an invitation and the admission it gave. | `invitationId`: `String` | `NoContent` (`{}`) |
| `redeemInvitation` | mutation | The invited person redeems the token and is admitted. | `body`: `RedeemInvitationRequest` | `NoContent` (`{}`) |
