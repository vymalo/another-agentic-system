# A person's schedules (v1)

- **Status:** ⚠️ partial · built in the orchestrator (issue #414), with a web screen at `/schedules`. The agent-kept schedules (`source: "agent"`) are tested against a fake agent only. *Verified 2026-12-05*: the application tests `schedules.rs` and the store testkit pass in memory. The Postgres adapter passes the same testkit on Postgres 16. *Unverified*: a deployed stack, and an adam-rs agent that serves `schedules/v1` (adam-rs PR 820, merged on 2026-12-05 but not in the image this repository pins). Only CI runs the end-to-end scenarios `dev/schedules-e2e.sh` and `dev/agent-schedules-e2e.sh`.
- **What it covers:** the four routes `listSchedules`, `createSchedule`, `getSchedule` and `deleteSchedule` (`/api/schedules`).
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A schedule sends a prompt to an agent at the times a person chose, in one thread of theirs. It works with any A2A agent and needs nothing from it. The orchestrator sends a plain A2A message, as it does for a person who types.

A schedule is **its owner's alone**. Nobody lists, reads or deletes another person's, and `admin` has no way in. A schedule that is not the caller's is a 404, the answer for an id that never existed.

## A schedule

| Member | Meaning |
|---|---|
| `id` | `s-` and 12 characters of `a-z0-9` |
| `source` | who keeps the clock: `orchestrator`, or `agent` when the agent keeps the schedule itself (see below) |
| `agent` | the agent the prompt is sent to |
| `prompt` | the words sent, as the person's message |
| `timetable` | `{kind: "cron", cron, zone}` or `{kind: "at", at}` |
| `createdAt`, `nextDue`, `lastFired` | times in RFC 3339. `nextDue` is absent once a schedule is spent. For `source: "agent"` they are the agent's own, read when you ask |
| `threadId` | the thread of the firings. It is absent until the first firing |
| `credential` | what the schedule was made with: `{kind: "person"}` or `{kind: "api_key", id}` (the key's id). See [Firing](#firing) |
| `state` | `active` or `stopped`. A stopped schedule never fires again. See [Stopping](schedules-v1/stopping.md) |
| `stoppedReason`, `stoppedAt` | present exactly when `state` is `stopped`: `key_gone`, `key_expired`, `permission_lost`, `person_erased` or `missed`, and when |
| `lastRefusal`, `lastRefusalAt` | present once a firing did not happen for a reason of the moment: `blocked`, `roles_stale`, `allowance`, `agent_unavailable` or `other`, and when. The schedule stays `active` |
| `pausedByBlock` | `true` while the kill switch holds the person and the schedule is `active`: it sends nothing until the block is lifted, and a time that came due in the block is not sent late. Absent otherwise |

## Timetables

- **`cron`** is five fields: minute, hour, day of month, month, day of week. Each field takes `*`, a number, a range `a-b`, a step (`*/n`, `a-b/n`) and lists of these. Months and weekdays may be names (`jan`, `mon`). Sunday is `0` or `7`. When both day fields are restricted, a day matches if either does. `zone` is `UTC` or an IANA zone such as `Europe/Paris`, and defaults to `UTC`.
- **`at`** is one instant, which MUST be in the future. The schedule fires once and is then spent. It stays listed until the person deletes it.

A time that a clock change skips runs once, late. A time that a clock change repeats runs once.

## Firing

The orchestrator fires what is due, once, from any replica. The message lands in the schedule's thread **as if the person had sent it**: the same checks, the same job or steer. Its `user_message` event has `origin: "schedule"`, so a client can label it.

The first firing makes the thread. Every later firing goes into it, so the person sees all firings in one place. Deleting a schedule keeps its thread.

A firing has no credential of its own. It reads the one the schedule was made with (`credential`).

- **`person`**: the schedule **follows the person**. Its ceiling is the roles it was made with. A firing is allowed the roles of the ceiling that the person holds **now**, under the deployment's policy of the day. That is never more than they had when they made it, and never more than they have today. Roles come from the person's last call with their own credential, as for a key that follows its maker. A person who loses a role loses it on their schedules at their next call. A schedule that then lacks `thread.write` or `agent.invoke` stops (`permission_lost`). A person not seen within `auth.followRoles.maxAgeHours` holds their schedules: nothing is claimed, and each fires once, late, after a sign-in. A deployment that records no roles (no `auth.jwt.rolesClaim`) has the ceiling alone.
- **`api_key`**: the schedule keeps the key's id and no roles. **Each firing reads the key again.** It reads the key's roles, its scopes and its expiry. The roles are the kept ones, or the maker's current ones for a key that follows its maker. So a schedule is never wider than the key that made it, in permissions or in time. A key that is revoked or expired stops the schedule ([Stopping](schedules-v1/stopping.md)).

**A late firing fires once.** If the orchestrator was down while a schedule came due, it fires once on recovery and arms the first time after that moment. It never replays every missed slot. A missed `at` fires once, late. An `at` schedule held because the person was not seen lately fires late, up to 24 hours after its time. Later than that, or if its time fell in a block, it stops as `missed` without firing. `lastRefusal` says why it was held. The next firing that succeeds clears `lastRefusal`.

A firing is at most once. Say the message is refused for a reason of the moment, such as a spent allowance or an agent that is gone. The schedule has then moved on and the next time is armed.

## Stopping

A schedule is `active` or `stopped`. It stops when its **authority** ends: its key is revoked or expires, or its credential loses the right to send. A reason of the moment, such as a spent allowance, never stops it. A stopped schedule stays listed with its `stoppedReason` until the person deletes it. It never fires again. The reasons, the refusals that leave a schedule `active`, the diagrams and the metrics are on [stopping](schedules-v1/stopping.md).

**A block skips the slot.** While the kill switch blocks the owner, a due schedule is not fired. After the lift, a slot that came due **while the owner was blocked is not fired late**: the schedule waits for its next slot. A slot that came due before the block began is still a late firing and fires once. A one-time schedule whose instant fell in a block stops as `missed`. See [the kill switch](kill-switch.md).

## Schedules the agent keeps

An agent whose live card lists the extension `https://agents.vymalo.com/a2a/extensions/schedules/v1` can keep the schedule itself. The orchestrator then makes the schedule **at the agent** and arms no timer. It keeps one row of its own: the schedule's id, its owner, the agent, the agent's id for it and the thread.

**Who decides.** `POST /api/schedules` takes an optional `source`.

| `source` | Result |
|---|---|
| absent | `agent` when the agent's card lists the extension on this call, `orchestrator` otherwise (also when the card cannot be read) |
| `orchestrator` | always the orchestrator, even when the agent offers |
| `agent` | the agent. When its card does not list the extension: **422 `agent_schedules_not_offered`**, nothing is stored |

The card is read on each call and never cached. Two cases always give `orchestrator`: an agent that each person gets of their own (provisioned per person), and an agent on the compact wire. Neither can take the operation yet.

**List and read.** The orchestrator asks the agent for its schedules and fills `nextDue` and `lastFired` from the answer. Only the caller's own rows are looked up. An agent that cannot answer leaves those two members absent, and the listing still succeeds.

**Delete.** The orchestrator deletes at the agent first, then removes the row. When the agent is unreachable the answer is the agent's error (502 or 503) and the row stays. When the agent's card no longer lists the extension the answer is **422 `agent_schedules_not_offered`** and the row stays. An agent that says it holds no such schedule counts as deleted.

**Firings.** Each firing is an ordinary task of the orchestrator at the agent, in the context `schedule/<id>@<due>`. The agent ran it already, so the orchestrator never sends the prompt again. Instead the schedule worker reads the agent's tasks with `ListTasks`. It tells each finished one to the schedule's thread. The thread gets the prompt as a `user_message` with `origin: "schedule"`, then the agent's answer as an `agent_message`. The thread is `done`, and the person's next message starts the next job. A firing that is still running is told when it ends.

The read is bounded: a card and up to four pages of `ListTasks` per agent, every 30 seconds, looking back 24 hours. An orchestrator that was down longer loses the thread record of older firings. The agent still ran them. A firing is told once, from any replica, because the key `schedule:<id>:<due>` makes a repeat a no-op.

**Refusals from the agent.**

| The agent says | The answer |
|---|---|
| `invalid params` (an interval or prompt it will not take) | 422 `agent_refused`, `at` is `timetable` |
| `unsupported operation` (its cap) | 409 `too_many_schedules` |
| anything else, or an answer that is not the contract's | the agent's error, nothing stored |

An agent keeps every schedule of the orchestrator under one caller. Its own cap on schedules per caller is therefore shared by all people. The agent's `minIntervalSecs` and `maxPromptBytes` are applied by the agent and come back as `agent_refused`.

## Pause and resume (draft amendment)

A draft amendment lets an agent pause and resume the schedules it keeps, for the kill switch. See [pause and resume](schedules-v1/pause.md).

## The routes

| Route | Answer |
|---|---|
| `GET /api/schedules?agent=` | 200 `{limit, held, items}`, ordered by `id`; `agent` keeps one agent's |
| `POST /api/schedules` | 201 with the schedule (200 as the procedure `createSchedule`). Body: `agent`, `prompt`, `timetable` and the optional `source` |
| `GET /api/schedules/{id}` | 200 |
| `DELETE /api/schedules/{id}` | 204 |

A person holds at most 50 schedules (`limit`).

## The refusals

A rule of the schedule is **422** with a `code` and `at`, the field of the request. No answer holds a word of the prompt.

| `code` | `at` | When |
|---|---|---|
| `bad_cron` | `timetable.cron` | not five valid fields, or longer than 200 characters |
| `never_fires` | `timetable.cron` | no day in the next eight years matches |
| `bad_zone` | `timetable.zone` | not an IANA zone this build knows |
| `at_in_past` | `timetable.at` | the instant is not after now |
| `empty_prompt` | `prompt` | the prompt is empty |
| `prompt_too_long` | `prompt` | longer than a message may be |
| `unknown_agent` | `agent` | an agent the caller may not use, or that nobody lists |
| `agent_schedules_not_offered` | `source` | `source: "agent"` for an agent whose card does not list `schedules/v1`, or a delete at one that no longer does |
| `agent_refused` | `timetable` | the agent refused the schedule for a reason of its own |
| `schedule_outlives_key` | `timetable` | the schedule is made with an API key and its first time is at or after the key's expiry |
| `agent_schedules_not_for_keys` | `source` | `source: "agent"` with an API key. The agent keeps the clock of such a schedule, so a key's schedule is always the orchestrator's. Leave `source` out |

The caller needs `thread.write` and `agent.invoke` over the agent, as for a message (403 otherwise). A person who holds 50 schedules gets **409 `too_many_schedules`**. A request that is not the JSON of the route, or whose `source` is neither `orchestrator` nor `agent`, is 400.

## The web screen

The web's **My schedules** page (in the account menu) lists a person's schedules and narrows them to one agent. It adds one from an agent, a prompt, and a cron with a zone or one instant. It deletes one after a confirmation. Each refusal appears beside its field, chosen by its `code` and `at`. A schedule with a thread links to it. An `at` schedule that has fired says "Done, it fired once". A stopped schedule says "Never: it is stopped" for its next time. A note under a schedule says what differs from the timetable. It shows a word and an icon, never a color alone. **Stopped** gives the `stoppedReason` in words and says it never sends again. **Held** (`blocked`, `roles_stale`) says what the person can do. **Skipped** (`allowance`, `agent_unavailable`, `other`) says the last time was lost. A refusal older than the last firing is not shown.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../web/e2e/__screens__/desktop-dark-schedules-page.png">
  <img src="../../web/e2e/__screens__/desktop-light-schedules-page.png" alt="The My schedules page: three schedules (a weekly one for Adam, a monthly one for Reviewer and a one-time one that is done), each with its timetable, next and last time, and a Delete button." width="720">
</picture>

*The list, from the web's mock server.*

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../web/e2e/__screens__/desktop-dark-schedules-refused.png">
  <img src="../../web/e2e/__screens__/desktop-light-schedules-refused.png" alt="The add form after a refusal: the cron expression field is marked and the words under it say it is not a cron expression." width="720">
</picture>

*A refusal under its field, from the web's mock server.*

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../web/e2e/__screens__/desktop-dark-schedules-stopped-and-held.png">
  <img src="../../web/e2e/__screens__/desktop-light-schedules-stopped-and-held.png" alt="The My schedules page with three notes: a schedule that is Held because the account is paused, one that is Held because the app has not seen the person signed in lately, and one that is Stopped because the API key that made it was revoked, each with what the person can do." width="720">
</picture>

*Two held schedules and a stopped one with its reason, from the web's mock server.*

The thread labels a message that a schedule sent with a small **Scheduled** badge. The web reads `metadata["vymalo.origin"] = "schedule"` on the message's `TEXT_MESSAGE_START`. The orchestrator's AG-UI projection writes that member for a message a schedule fired, and for an MCP client's (`mcp`); the chat's have none.

For agents: [schedules](../../.agents/docs/api/schedules-v1.md).
