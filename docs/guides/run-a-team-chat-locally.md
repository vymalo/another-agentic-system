---
sidebarTitle: Run a team chat locally
---

# Run a team chat locally

This page shows a team of three agents working in one chat on your machine. You save a team, start a chat with it, answer two hand-offs and one checkpoint, and read the log. The agents are test doubles, so nothing leaves your machine and no model or key is needed.

The same steps run as a script, `dev/team-e2e.sh`, which checks each one.

## Before you start

- The local stack from [Run it locally](../getting-started.md) is up: `docker compose --profile app up -d --build --wait`. Rebuild once if you had it running before this page existed, so the new mock agent and the user `team@example.com` exist.
- `curl` and `jq` are installed.

## The team

Three agents, `mock-team-planner`, `mock-team-writer` and `mock-team-reviewer`, are listed in `dev/agents.yaml`. They are three names for one small WireMock service, `mock-team` (`dev/wiremock/team/`). It answers as the member the orchestrator names in the message it sends:

| Member | What the mock answers | Last line of its answer |
|---|---|---|
| `planner` (lead) | a plan | `@writer Write the release notes for version 2 from this plan.` |
| `writer` | a draft | `@reviewer Check the draft for tone and accuracy.` |
| `reviewer` | a review | `[checkpoint: The notes are ready to publish. Please confirm.]` |

The mock does not hand off or pause. It only writes those last lines. The orchestrator reads them and does the rest. A last line that starts with `@name` is [a hand-off](../api/team-handoffs-v1.md#writing-a-hand-off). A last line `[checkpoint: ...]` is [a checkpoint](../api/team-checkpoints-v1.md#asking-for-a-checkpoint).

## Run the script

```sh [terminal]
dev/team-e2e.sh
```

It prints one `ok` or `FAIL` line per check. To run it with the other scenarios, use `dev/e2e-all.sh team`.

## Do it by hand

### 1. Save the preset

A preset is a saved team. This one is `release-notes`. Save it as `preset.json`:

```json
{
  "name": "release-notes",
  "title": "Release notes",
  "lead": "planner",
  "members": [
    {"name": "planner", "target": {"agentId": "mock-team-planner"}, "role": "Plans the work and hands it to the writer."},
    {"name": "writer", "target": {"agentId": "mock-team-writer"}, "role": "Writes the draft and hands it to the reviewer."},
    {"name": "reviewer", "target": {"agentId": "mock-team-reviewer"}, "role": "Checks the draft and asks the person to confirm."}
  ],
  "charter": "Write short release notes. Work in this order: the planner, the writer, the reviewer.",
  "maxHandoffs": 6,
  "handoffApproval": "ask",
  "pushTokens": 4000
}
```

Every field is explained in [Teams](../api/teams-v1.md). `handoffApproval: "ask"` means each hand-off waits for you.

In the web, sign in as `team@example.com` and open **My teams** in the account menu. The form has the same fields. To call the API instead, use `dev/lib/rpc.sh`, which the scripts use:

```sh [terminal]
base=http://127.0.0.1:8080
id_header=$(sh dev/auth-header.sh team@example.com)
. dev/lib/rpc.sh
rpc createTeam body:=@preset.json
```

The answer holds the preset's `id`. Keep it.

### 2. Start a chat with the team

In the web, open a new chat. A chip in the box's toolbar offers **No team** and your preset by title. Pick **Release notes** and send `Write the release notes for version 2.` The agent menu does not matter: a team chat is the lead's.

You see:

- the planner's plan;
- a **hand-off card**: `@planner hands off to @writer`, the planner's note as plain text, and four buttons, Approve, Edit, Redirect and Stop.

The chat now waits for you. To start the same chat from a script, send a run whose `forwardedProps` holds `{"vymalo.team": "<the preset id>"}` ([Running a team's turns](../api/team-dispatch-v1.md#forming-a-team)); `dev/team-e2e.sh` shows the whole input.

### 3. Answer the first hand-off

Press **Approve**. The web calls `decideHandoff`. By hand:

```sh [terminal]
rpc decideHandoff threadId="$THREAD" proposal:=1 body:='{"decision":"approve"}'
```

The card changes to approved. The writer's turn runs, and a second hand-off card appears: `@writer hands off to @reviewer`. Approve it too, with `proposal:=2`.

Try **Edit** to change the note the next member gets. Try **Redirect** to send it to another member. Try **Stop** to end the chain and take the floor back. [Answering a hand-off](../api/teams-v1.md#answering-a-hand-off) lists every answer.

### 4. Continue the checkpoint

The reviewer ends with `[checkpoint: ...]`, so the chat pauses and shows a **checkpoint card** with the reason and one button, Continue. A checkpoint wins over a hand-off: a member that asks for both pauses the team and hands nothing on.

Press **Continue**, or:

```sh [terminal]
rpc decideCheckpoint threadId="$THREAD" checkpoint:=1 body:='{"decision":"continue"}'
```

The chat is `idle` and the floor is yours again. The web says "Idle": the job is over and the work is not finished ([Running a team's turns](../api/team-dispatch-v1.md#settling-the-thread)). Continue starts no turn.

## Read the log

The log is the truth of a team chat. Export it and list the team's events:

```sh [terminal]
rpc_cat exportThread threadId="$THREAD" | jq -c '.events[] | select(.kind | test("team|turn|handoff|fan_in")) | {seq, kind, data}'
```

For this run you read:

| Event | What it says |
|---|---|
| `team_formed` | a copy of the preset: lead, members and the cap. Deleting the preset later changes nothing here |
| `turn_started`, `turn_finished` | which member ran, one pair per turn: planner, writer, reviewer |
| `handoff_proposed` | `from`, `to`, a `proposal` number and the member's `note` |
| `handoff_decided` | your answer, or the timer's (`auto`, `expired`) |
| `team_checkpoint` | first the member's `reason`; then, after you press Continue, your `decision` |

## See who spoke

The `vymalo.team` card lists the members and the lead ([the team frame](../api/team-frame-v1.md)). A member's turn is a sub-agent in the AG-UI stream, and it carries `metadata["vymalo.member"]`. To print them:

```sh [terminal]
rpc_events connectThread threadId="$THREAD" mode=run | jq -c 'select(.type == "SUBAGENT_STARTED") | {member: .metadata["vymalo.member"]}'
```

On this stack the stream shows the label for the lead's turn only. The later members' turns are not in this replay, and the lead's words carry no label. Read who said what in the log instead. The `turn_started` and `turn_finished` events name the member. The words are in the log in turn order. `dev/team-e2e.sh` asserts the lead's label and that the log holds each member's words.

## What this example does not show

- **The label of the later members.** See the section above. It is an open question for the owner.
- **The web does not draw the member label yet.** The stream carries it, and the web does not read it ([the web of a team](../api/team-web-v1.md#not-drawn-yet)). The chat shows the agent's name, not the member's.
- **`read_thread` and the team summary.** A member reads the thread with the `read_thread` tool, which an agent calls over MCP. A WireMock agent calls no tool, and a summary needs 50 events and a utility model. The tool is tested in Rust ([Reading a team's thread](../api/team-reading-v1.md)).
- **The members' own tokens.** Only the lead's agent may call the team tools today.

## Clean up

```sh [terminal]
rpc deleteTeam teamId="$TEAM_ID"
```
