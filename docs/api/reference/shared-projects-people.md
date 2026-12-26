# People of a project

[Index](../reference.md). Who is in a project, and how they join: [the contract](../shared-projects-v1.md).

Chats, agents and documents several people use. Off without the `projects` section: every procedure answers 404 `projects_off`.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listProjectPeople` | query | Lists the people of a project, never an e-mail. | `projectId`: `String` | `ProjectPerson[]` |
| `setProjectRole` | mutation | Makes a person a manager or a member. | `projectId`: `String`, `personId`: `String`, `body`: `SetProjectRoleRequest` | `ProjectPerson` |
| `removeProjectPerson` | mutation | Removes a person, or leaves the project. | `projectId`: `String`, `personId`: `String` | `NoContent` (`{}`) |
| `listProjectInvitations` | query | Lists the invitations, never who accepted. | `projectId`: `String` | `ProjectInvitation[]` |
| `createProjectInvitation` | mutation | Makes an invitation; its code is shown once. | `projectId`: `String`, `body`: `CreateProjectInvitationRequest` | `ProjectInvitationIssued` |
| `revokeProjectInvitation` | mutation | Ends an open invitation. | `projectId`: `String`, `invitationId`: `String` | `NoContent` (`{}`) |
| `previewProjectInvitation` | query | Reads what an invitation is to, and joins nothing. | `body`: `PreviewProjectInvitationRequest` | `ProjectInvitationPreview` |
| `acceptProjectInvitation` | mutation | Joins the project of a code. | `body`: `AcceptProjectInvitationRequest` | `Project` |
