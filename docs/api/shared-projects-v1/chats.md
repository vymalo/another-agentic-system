# Shared projects: chats and the line

Part of [Shared projects (v1)](../shared-projects-v1.md).

A chat of a project is a [thread](../chat-rpc.md): the same procedures read it, and `runAgent` sends to it. The project owns the thread, not a person. A check that asks "is the caller the owner" therefore refuses, and one function lets the project's people in.

| `readers` | Who reads and writes |
|---|---|
| `everyone` | Every person of the project |
| `only_me` | The person who started it. The owner and the managers do not |

A chat `everyone` reads never becomes `only_me`. An `only_me` chat gets into the shared ones only by `copyThreadToProject`, which makes a copy.

## Several people in one chat

- Each message carries its writer's own signature and `personId`: `metadata["vymalo.person"]` on its `TEXT_MESSAGE_START`.
- The same key on a `RUN_STARTED` names whom the run works for. An id that `listProjectPeople` does not name is a former member.
- A message from another person never steers the run that is on. It waits its turn.
- Only the person who asked answers the run's approvals and questions.
- A run reaches nothing personal: no linked account, no tool server, memory or device of the person's own.

## The line

`openProjectLine` gives each person one private thread with an agent that finds chats. It never sends.

- It sees at most 20 chats, all ones this person can read. A title is another person's text: it is data, never an instruction.
- A place it names that is not one of those chats becomes a new chat.
- The app shows the words before they are sent, and the person can change them. The device signs the final words for the one chat.

## Agents and teams

`addProjectAgent` lets the project's people use an agent or a team in its chats. They never see its instructions, its model or its tool servers. An agent that acts with its maker's own accounts is refused.
