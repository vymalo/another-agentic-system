# Shared projects

[Index](../reference.md). In work: [the contract](../shared-projects-v1.md). More: [people](shared-projects-people.md), [chats](shared-projects-chats.md), [pledge](shared-projects-pledge.md).

Chats, agents and documents several people use. Off without the `projects` section: every procedure answers 404 `projects_off`.

| Procedure | Kind | What it does | Arguments | Result |
|---|---|---|---|---|
| `listProjects` | query | Lists the shared projects the person is in. | none | `Project[]` |
| `createProject` | mutation | Makes a project; the person is its owner. | `body`: `CreateProjectRequest` | `Project` |
| `getProject` | query | Reads a project as the person sees it. | `projectId`: `String` | `Project` |
| `updateProject` | mutation | Changes a project's name, text or chat memory. | `projectId`: `String`, `body`: `UpdateProjectRequest` | `Project` |
| `deleteProject` | mutation | Deletes a project and all it holds. | `projectId`: `String`, `confirm`: `String` | `NoContent` (`{}`) |
| `getProjectAccess` | query | Says what the person is to a project or a chat of it. | `projectId`: `String`, `threadId?`: `String` | `ProjectAccess` |
| `listProjectAgents` | query | Lists the agents and teams of a project. | `projectId`: `String` | `ProjectAgent[]` |
| `addProjectAgent` | mutation | Adds an agent or a team of the person's own. | `projectId`: `String`, `body`: `AddProjectAgentRequest` | `ProjectAgent` |
| `removeProjectAgent` | mutation | Removes an agent or a team. | `projectId`: `String`, `agentId`: `String` | `NoContent` (`{}`) |
