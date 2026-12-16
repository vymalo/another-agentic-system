---
sidebarTitle: "Team frame (v1)"
---

# The members of a team thread, as a client sees them (v1)

- **Status:** contract written 2026-12-14 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T8b (a draft amendment, in the pull request that built it). It describes what the orchestrator does. *Verified 2026-12-14*: the tests of `orch-core`, `orch-agui-projection` and the web's mock server. *Unverified*: a client that draws it, and a deployed stack.
- **What it covers:** the one frame that says who is on a team thread, and the one metadata key that says which member spoke. The log events they come from are in [Teams](teams-v1.md#the-log-and-the-bindings-of-a-team-thread). The rest of the binding is in [the AG-UI log-event table](agui/outbound-log-event-ag-ui-continued-2.md).
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A client needs two things that no other frame says. One is the member that wrote a message. The other is the list of members, for a picker that redirects a hand-off ([Answering a hand-off](teams-v1.md#answering-a-hand-off)). Both come from the team's log. Both are the owner's alone. **A reader of a shared thread gets neither**, because the reader's copy of every team event says nothing.

## The `vymalo.team` card

| | |
|---|---|
| Frame | `ACTIVITY_SNAPSHOT{messageId:"team", activityType:"vymalo.team", replace:true, content, metadata:{"vymalo.actor"}}` |
| Content | `{lead?, members:[{name, agent, role}], at}` |
| Said | on `team_formed`, on `team_member_added` and on `team_member_removed`, each time with the whole list the thread has then |
| Run | inside the run. An event that arrives with no run open opens one and closes it, as a hand-off does |
| Not said | for a thread that is no team's, and for `turn_started`, `turn_finished`, `fan_in` and `team_capped`, which still say no frame |

`lead` is the member an unaddressed message goes to. Every `name` and `lead` is a member name the core checked, and `agent` is an agent id. **`role` is the preset's text**, at most 280 characters. Treat it as untrusted. A client shows it as plain text, never as markup, a link or something to run. The card replaces itself under one id, so a client keeps the last one it saw.

A client that reconnects with a cursor past the card keeps the card it already holds. The stream does not say it again. A client that connects with no cursor gets it in its place in the replay.

## The member of a message

`vymalo.member` is a key of the `metadata` of two frames: the `SUBAGENT_STARTED` of a member's turn, and the `TEXT_MESSAGE_START` of the agent's words in it. Its value is a member name.

The core picks the member with one rule, the same that labels a step in `read_thread` ([Reading a team's thread](team-reading-v1.md)):

1. The agent runs **one** member of the team: that member.
2. The agent runs several members, and **exactly one** of them has a turn running (`turn_started` without its `turn_finished`): that member.
3. Anything else: the key is **absent**. A client shows the agent's name, as it did before.

A person's message, a status line and a thread that is no team's never carry the key.

### The note that settles the thread

When the floor goes back to the person, the core writes a `completed` status of the lead's agent, with a note ("You continued the checkpoint, so the team is idle."). The note is the orchestrator's words, not the lead's. When no member's turn runs and no invocation is open, the projection draws it as one `TEXT_MESSAGE_START` with the id `st-<seq>`, the name `orchestrator`, the actor `system`, **no** `subagentRunId` and no `vymalo.member`. It opens no `SUBAGENT_STARTED`. A replay and the live stream say the same.

## What no frame does

- It never says a hand-off, a checkpoint or a note: those are [their own cards](teams-v1.md#answering-a-hand-off).
- It adds no route. Adding and removing members of a running thread has none yet: the events exist, and the card says them when something writes them.
- It holds no tier, no model and no number a client could mistake for a limit.
