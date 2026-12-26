# Identity (v1): the project

Part of [A2A extension: identity (v1)](../person-v1.md). A message of a [shared project](../shared-projects-v1.md) says so in the claim `project`.

| Member | Meaning |
|---|---|
| `id` | The project's id |
| `role` | `owner`, `manager` or `member`: what the person is in it when the message is sent |
| `memory` | Optional: what the run may do with the project's memory |

| `memory` | The run |
|---|---|
| `write` | Reads the project's memory and adds to it. Everybody in the project reads the chat |
| `read` | Reads it and adds nothing. One person reads the chat |
| left out | Has no memory at all |

Which chat gets which: [the memory of a project](../shared-projects-v1/memory.md).

- **Never the person's own memory.** In a project, an agent uses the project's memory or none.
- `sub` is the person whose message started the run, not the project. The assertion holds no `links`.
- **Only an agent that reads the claim is told of a person.** Its card says `project: true`. Any other agent gets no assertion for a message of a project, and one that says `required` gets no message. Without the claim, it would take the message for one of the person's own.
- An agent refuses a role or a member it does not know, as for every claim.

Example: [vector, a message of a project](vectors-project.md).
