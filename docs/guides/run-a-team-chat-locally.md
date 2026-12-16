---
sidebarTitle: Run a team chat locally
---

# Run a team chat locally

This page shows a team of three agents working in one chat on your machine. You save a team, start a chat with it, answer two hand-offs and one checkpoint, and read the log. The agents are test doubles, so nothing leaves your machine and no model or key is needed.

The same steps run as a script, `dev/team-e2e.sh`, which checks each one. A second script, `dev/team-lead-e2e.sh`, shows a lead that reads its thread ([below](#read-the-thread-as-the-lead)).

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
rpc_events connectThread threadId="$THREAD" mode=run | jq -c 'select(.type == "SUBAGENT_STARTED" or .type == "TEXT_MESSAGE_START") | {type, member: .metadata["vymalo.member"]}'
```

`dev/team-e2e.sh` asserts that the three turns and their words carry `planner`, `writer` and `reviewer`, in that order. The log tells the same story: `turn_started` and `turn_finished` name the member, and the words are in turn order.

## Read the thread as the lead

A WireMock member calls no tool. To see `read_thread`, the lead is an agent that does: `team-lead`, a folder agent (`dev/agents/team-lead/agent`) on a scripted model (`mock-team-lead`, `dev/wiremock/model/mappings/team-lead.json`). The script is the model, so it calls the same tools every run. `dev/team-lead-e2e.sh` runs it:

```sh [terminal]
dev/team-lead-e2e.sh
```

It saves the preset `lead-reads`, with the lead `lead` (agent `team-lead`) and the member `helper`, and starts a chat with it. Two messages follow:

1. A message with `[mock:team-read]`. The lead reads the steps of the thread 30 times with `read_thread` (`include: "steps"`), one call a turn. Each call is a tool step, which is two `agent_step` events, so the log passes 60 events. The lead says how many times it read, and the thread ends `done`.
2. A message with `[mock:team-summary]`. The lead calls `read_thread` with `include: "summary"`. The log has 50 events or more. So the orchestrator asks its `description` model. The model answers "Mock thread description." The orchestrator writes a `team_summary` event for the range from event 1 to the last multiple of 50. The lead's words repeat the text ([Reading a team's thread](../api/team-reading-v1.md#the-summary)).

The script reads the model's journal to check that each result went back to the lead: a page of `pieces`, then the summary. Read the same events by hand:

```sh [terminal]
rpc_cat exportThread threadId="$THREAD" | jq -c '.events[] | select(.kind == "team_summary") | {seq, data}'
```

## What this example does not show

- **The members' own tokens.** Only the lead's agent may call the team tools today. The member `helper` gets no turn.
- **A summary the model wrote.** The model behind the summary is the stack's script, so its text never changes.

## Clean up

```sh [terminal]
rpc deleteTeam teamId="$TEAM_ID"
```
