# Chats of a project

[Index](../reference.md). Its chats, and the line that finds them: [the contract](../shared-projects-v1.md).

Chats, agents and documents several people use. Off without the `projects` section: every procedure answers 404 `projects_off`.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listProjectThreads` | query | Lists the chats the person can read. | `projectId`: `String`, `readers?`: `ProjectReaders`, `cursor?`: `String`, `limit?`: `Int` | `ProjectThreadPage` |
| `createProjectThread` | mutation | Makes an empty chat. | `projectId`: `String`, `body`: `CreateProjectThreadRequest` | `ProjectThread` |
| `copyThreadToProject` | mutation | Copies a thread of the person's own into the project. | `projectId`: `String`, `body`: `CopyThreadToProjectRequest` | `ProjectThread` |
| `openProjectLine` | mutation | Opens the person's private line, which finds chats. | `projectId`: `String` | `ProjectLine` |
| `listProjectProposals` | query | Lists where the line suggested to send words. | `projectId`: `String` | `ProjectProposal[]` |
| `closeProjectProposal` | mutation | Says where the words were sent, or that they were not. | `projectId`: `String`, `proposalId`: `String`, `body`: `CloseProjectProposalRequest` | `ProjectProposal` |
