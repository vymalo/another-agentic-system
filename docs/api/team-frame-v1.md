---
sidebarTitle: "Team frame (v1)"
---

# The members of a team thread, as a client sees them (v1)

- **Status:** contract written 2026-12-14 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T8b. *Unverified* in a client and a deployed stack.
- **Covers:** the frame that says who is on a team thread, and the key that says which member spoke ([part two](team-frame-v1/member-of-a-message.md)). Their log events are in [Teams](teams-v1.md#the-log-and-the-bindings-of-a-team-thread).

The list of members feeds a picker that redirects a hand-off ([Answering a hand-off](teams-v1.md#answering-a-hand-off)). It is the owner's alone: **a reader of a shared thread gets neither it nor the member keys.**

## The `vymalo.team` card

| | |
|---|---|
| Frame | `ACTIVITY_SNAPSHOT{messageId:"team", activityType:"vymalo.team", replace:true, content, metadata:{"vymalo.actor"}}` |
| Content | `{lead?, members:[{name, agent, role}], at}` |
| Said | on `team_formed`, `team_member_added` and `team_member_removed`, each time with the whole list |
| Not said | for a thread that is no team's, and for `turn_started`, `turn_finished`, `fan_in` and `team_capped` |

`lead` is the member an unaddressed message goes to. `name` and `lead` are member names the core checked; `agent` is an agent id. **`role` is the preset's text**, at most 280 characters, untrusted: show it as plain text. The card replaces itself under one id: keep the last.

## What no frame does

It says no hand-off, checkpoint or note: those are [their own cards](teams-v1.md#answering-a-hand-off). It adds no route.
