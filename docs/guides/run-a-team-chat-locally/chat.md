# Chat, hand-offs and the checkpoint

Part of [Run a team chat locally](../run-a-team-chat-locally.md).

## Start the chat

In the web, open a new chat, pick **Release notes** on the toolbar chip and send `Write the release notes for version 2.` (the agent menu does not matter: a team chat is the lead's). You see the planner's plan and a **hand-off card**: `@planner hands off to @writer`, the note, and Approve, Edit, Redirect, Stop. The chat waits for you.

From a script, send a run with `forwardedProps` `{"vymalo.team": "<the preset id>"}` ([forming a team](../../api/team-dispatch-v1.md#forming-a-team)); `dev/team-e2e.sh` shows the whole input.

## Answer the hand-offs

**Approve** calls `decideHandoff`. By hand:

```sh [terminal]
rpc decideHandoff threadId="$THREAD" proposal:=1 body:='{"decision":"approve"}'
```

The writer's turn runs and a second card appears, `@writer hands off to @reviewer`; approve with `proposal:=2`. **Edit** changes the next member's note, **Redirect** sends it to another member, **Stop** ends the chain and gives you the floor ([every answer](../../api/teams-v1.md#answering-a-hand-off)).

Next: [the checkpoint](checkpoint.md).
