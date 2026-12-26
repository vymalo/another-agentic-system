# Shared projects: the line

Part of [Shared projects (v1)](../shared-projects-v1.md).

`openProjectLine` answers the caller's own line: a thread that only they read, made by the first call. Its agent finds the chat a message belongs in and suggests it. The person's device sends.

## The two tools

The agent of a line gets two [thread tools](../thread-tools-v1/the-tools-team.md). No other thread lists them, and a call by name there is an unknown tool. They disappear when the person leaves the project.

| Tool | Arguments | Answer |
|---|---|---|
| `project_chats` | `{query?}` | `{notice, chats: [{threadId, title, description, readers, running, updatedAt}], agents: [{agentId or teamId, title, description}]}`, at most 20 chats |
| `project_propose` | `{text, places: [{threadId?, title?, readers?, agentId?, teamId?, why?}]}`, 1 to 4 places, best first | `{proposal, next}`, the `ProjectProposal` that was kept |

`project_chats` puts first the chats whose title or description shares words with the query. The newest others fill what is left. It compares the 1,000 newest chats the person can read. A chat whose agent left the project is not listed.

## What a trick in a title cannot do

A title is another person's text, and an agent may obey it. The orchestrator therefore believes little of a suggestion:

- Each chat is read again when it is suggested. A chat the person cannot read becomes a new chat, `only_me`, and none of the agent's words for that place are kept.
- The title and the readers of a chat that is there come from the chat, never from the agent.
- A new chat is `only_me` unless the agent says `everyone`. The person sees which before they send.
- A new chat is with an agent or a team only when the project has it now. Anything else is a normal chat.
- No tool sends.

## The suggestion

The line's stream carries each suggestion as a [`vymalo.project-proposal`](../agui/schemas/activities.md) activity. It comes again with the same id and `replace: true` when the person decides.

`listProjectProposals` answers the caller's 20 newest. `closeProjectProposal` says what the person did. With `sentTo` the state is `sent`, and without it `closed`. `sentTo` must be a chat the person can read, or the answer is 404 `project_not_found`. A second decision gets 409 `proposal_closed`.

The app shows the words before they are sent, and the person can change them. The device signs the final words for the one chat.

## Which agent

[`projects.lineAgent`](../config/people/projects.md) names the agent of every line. Without it a line gets the agent the person's chats start with. A deployment that names another agent later gives each person a new line.
