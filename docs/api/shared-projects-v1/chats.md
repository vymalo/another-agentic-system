# Shared projects: chats and the line

Part of [Shared projects (v1)](../shared-projects-v1.md).

A chat of a project is a [thread](../chat-rpc.md): the same procedures read it, and `runAgent` sends to it. The project owns the thread, not a person. A check that asks "is the caller the owner" therefore refuses, and one function lets the project's people in.

| `readers` | Who reads and writes |
|---|---|
| `everyone` | Every person of the project |
| `only_me` | The person who started it. The owner and the managers do not |

A chat made with no `title` gets the first words of its first message, as [any thread](../agui/thread/titles.md) does.

A chat `everyone` reads never becomes `only_me`. An `only_me` chat gets into the shared ones only by `copyThreadToProject`, which makes a copy.

## Several people in one chat

- Each message carries its writer's own signature and `personId`: `metadata["vymalo.person"]` on its `TEXT_MESSAGE_START`.
- The same key on a `RUN_STARTED` names whom the run works for. An id that `listProjectPeople` does not name is a former member.
- A message from another person never steers the run that is on, and never stops it. It waits its turn.
- Only the person who asked answers the run's approvals and questions. They, the owner and the managers can stop it.
- A run reaches nothing personal: no linked account, no tool server, memory or device of the person's own.

## A message that waits

A `runAgent` is accepted at once, with or without `vymalo.send`. Its `TEXT_MESSAGE_START` carries `vymalo.delivery: "wait"`. Its `RUN_STARTED` still names the person whose question is answered.

```mermaid
sequenceDiagram
    accTitle: Two people in one chat
    participant A as Ana
    participant B as Ben
    participant O as Orchestrator
    A->>O: runAgent, message a1
    O-->>A: RUN_STARTED, vymalo.person Ana
    B->>O: runAgent, message b1
    O-->>B: RUN_STARTED, vymalo.person Ana, then b1 with vymalo.delivery wait
    Note over O: the agent ends its answer to a1
    O-->>B: RUN_STARTED, vymalo.person Ben, then vymalo.waiting b1 started
```

```mermaid
stateDiagram-v2
    accTitle: A message that waits
    [*] --> waiting: a run of another person is on, or the project is paused
    waiting --> started: its turn, the oldest first
    waiting --> expired: 24 hours old
    waiting --> left: its writer is out of the project
    waiting --> refused: over 20 messages or 256 KiB
    started --> [*]
    expired --> [*]
    left --> [*]
```

- `CUSTOM` `vymalo.waiting` says what became of it: `{messageId, person, outcome, at}`. `outcome` is `started`, `expired` or `left`.
- Each message is a run of its own, under its own signature. An `expired` one is sent again by its writer.
- A new pledge or a new owner ends the pause and starts what waits.
- What one person sends after another while the agent works is one turn. Their follow-up runs before anybody who waits.
- A project that is paused goes on with nothing. An answer to a tool call or a card is 409 `project_paused`.
- The orchestrator looks for what is overdue every 30 seconds, so `expired` and `left` need no message to bring them on.

## A run that a limit stops

The service that counts the work refuses the agent's next call. The run stands still, the thread is `blocked`, and the agent's words say why. Nobody has to write for it to go on.

```mermaid
sequenceDiagram
    accTitle: A run goes on after a higher limit
    participant B as Ben
    participant O as Orchestrator
    participant A as The agent
    participant W as The owner
    B->>O: runAgent, message b1
    O->>A: b1
    A-->>O: input-required, adam.wait project_limit_reached
    O-->>B: blocked, with the agent's words
    W->>O: putProjectPledge, a higher limit
    O->>A: adam.resume, no words
    A-->>O: the answer
    O-->>B: working, then the answer
```

```mermaid
stateDiagram-v2
    accTitle: A run that a limit stopped
    [*] --> stands: a limit is met
    stands --> tried: a new pledge or owner, a message of somebody else, or it is time
    tried --> stands: the limit still holds, and nobody is told again
    tried --> works: the agent answers
    stands --> works: the person who asked writes
    stands --> ended: a stop, 24 hours, or only the asker's own share is used and somebody waits
    works --> [*]
    ended --> [*]
```

- The first try follows at once. The next ones come 10, 20 and 40 minutes later, then every hour. A new pledge or a new owner starts the waits over. One try is on its way at a time, and a change during it is tried right after it.
- `adam.wait` names the limit: `project_limit_reached`, `project_person_limit_reached`, `project_owner_exhausted` or `project_pledge_required`. A run of an agent that names none stays `blocked` until the person who asked writes.
- The run works under the signature of its message, which is good for 24 hours. Then it ends, and its writer asks again.

## What a chat does not have

- Tool servers, comments, forks, share links, changing a team, schedules, deleting one chat and notifications answer as for a thread that is not the caller's.
- `POST /api/threads/{threadId}/attachments` is 404. Send files with [`/api/files`](../files.md).
- The files people send belong to the chat. Every reader opens them, and nobody deletes one alone.

## Copying a chat in

`copyThreadToProject` makes a new chat of the project from a thread of the caller's own, or from their `only_me` chat of the same project. `until` names the last message that goes along. The first thread stays as it is, and nothing in the copy names it.

| Goes along | Stays behind |
|---|---|
| What the person and the agents said | Reasoning, tool calls, steps and usage |
| Pictures and files, the person's and those the agents handed over | Signatures, comments, share links |
| The title | Messages that still wait |

- The words are `thread_imported` events with the source `copy`: messages with `imported: true` and, for the person's own, `vymalo.person`. Long chats use several events, and no word is cut.
- The chat is with the deployment's default agent. Nothing runs until somebody writes, and the agent is then told the old conversation, as after an [import](../thread-import-v1.md).
- A temporary chat, a helper's chat and an empty one are 422 `project_invalid`. A chat that `everyone` reads is 404.

## A person who is out

Their run stops, what they had waiting is `left`, and a stream they had open ends within 5 seconds. They still read their own `only_me` chats and write in none.

When their account is erased, those chats go. In the shared ones each of their messages stays in its place with no words, files or answers. A title in their words goes too, and the next message gives a new one. A file that somebody else sent on stays, and so does an upload no message ever named. While a run of theirs has not ended, the erase answers 409 and asks to be called again.

## The line

`openProjectLine` gives each person one private thread with an agent that finds chats. It never sends: [the line](line.md).

## Agents and teams

`addProjectAgent` lets the project's people use one of the caller's own [cloud agents](../shared-cloud-agents-v1.md) or [teams](../teams-v1.md) in its chats. `createProjectThread` names it with `agentId` or `teamId`. A chat that names neither is with the deployment's default agent.

- It stays its maker's. A change the maker makes counts in the project too. A chat with a team keeps the team it started with.
- The project's people read its title and description. Of a team they read each member's name, agent and role. They never see instructions, a model, a tool server or a charter.
- 409 `project_agent_not_shareable`: the agent acts with its maker's own accounts or model key, or the team has another person's agent in it.
- It leaves the project when somebody removes it and when its maker leaves. What it works on stops, and a new message to its chat is 404 `project_agent_not_found`, for its maker too. The chat can still be read.
- In a chat with a team, only the person who asked answers a hand-off or a checkpoint. While the project is paused, a hand-off can only be stopped.
- An agent in a project's chat has none of the tool servers its maker gave it.
