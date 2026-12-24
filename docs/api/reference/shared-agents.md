# Shared agents

[Index](../reference.md). A person's cloud agent, and the people its creator invites: [the contract](../shared-cloud-agents-v1.md).

A person's own cloud agents. Off unless the deployment sets `cloudAgents`. A form carries up to 1000 skills. Each has a `name`, a `description` and a `text`. The offer says the limits, and [the configuration page](../config/platform/cloud-agents.md) says the rules.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `getCloudAgentAccess` | query | Says whether the person made a cloud agent or is a member of it; 404 for anybody else. | `id`: `String` | `CloudAgentAccess` |
| `listSharedCloudAgents` | query | Lists the cloud agents other people share with the person. | none | `SharedCloudAgent[]` |
| `acceptCloudAgentInvitation` | mutation | Makes the person a member of a cloud agent, by the code of an invitation. | `body`: `AcceptCloudAgentInvitationRequest` | `SharedCloudAgent` |
| `listCloudAgentInvitations` | query | Lists the invitations to the person's own cloud agent, never who accepted. | `id`: `String` | `CloudAgentInvitation[]` |
| `createCloudAgentInvitation` | mutation | Makes an invitation to the person's own cloud agent; its code is shown once. | `id`: `String`, `body`: `CreateCloudAgentInvitationRequest` | `CloudAgentInvitationIssued` |
| `revokeCloudAgentInvitation` | mutation | Ends an invitation, and the membership of who accepted it. | `id`: `String`, `invitationId`: `String` | `NoContent` (`{}`) |
