# A person's schedules (v1)

- **Status:** built in the orchestrator (issue #414), with a web screen at `/schedules`. *Verified 2026-12-05*: the application tests `schedules.rs` and the store testkit pass in memory. The Postgres adapter passes the same testkit on Postgres 16. *Unverified*: a deployed stack, and the end-to-end scenario `dev/schedules-e2e.sh`, which only CI runs.
- **What it covers:** the four routes `listSchedules`, `createSchedule`, `getSchedule` and `deleteSchedule` (`/api/schedules`).
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A schedule sends a prompt to an agent at the times a person chose, in one thread of theirs. It works with any A2A agent and needs nothing from it. The orchestrator sends a plain A2A message, as it does for a person who types.

A schedule is **its owner's alone**. Nobody lists, reads or deletes another person's, and `admin` has no way in. A schedule that is not the caller's is a 404, the answer for an id that never existed.

## A schedule

| Member | Meaning |
|---|---|
| `id` | `s-` and 12 characters of `a-z0-9` |
| `source` | who keeps the clock: `orchestrator`. A later value, `agent`, means the agent keeps it |
| `agent` | the agent the prompt is sent to |
| `prompt` | the words sent, as the person's message |
| `timetable` | `{kind: "cron", cron, zone}` or `{kind: "at", at}` |
| `createdAt`, `nextDue`, `lastFired` | times in RFC 3339. `nextDue` is absent once a schedule is spent |
| `threadId` | the thread of the firings. It is absent until the first firing |

## Timetables

- **`cron`** is five fields: minute, hour, day of month, month, day of week. Each field takes `*`, a number, a range `a-b`, a step (`*/n`, `a-b/n`) and lists of these. Months and weekdays may be names (`jan`, `mon`). Sunday is `0` or `7`. When both day fields are restricted, a day matches if either does. `zone` is `UTC` or an IANA zone such as `Europe/Paris`, and defaults to `UTC`.
- **`at`** is one instant, which MUST be in the future. The schedule fires once and is then spent. It stays listed until the person deletes it.

A time that a clock change skips runs once, late. A time that a clock change repeats runs once.

## Firing

The orchestrator fires what is due, once, from any replica. The message lands in the schedule's thread **as if the person had sent it**: the same checks, the same job or steer. Its `user_message` event has `origin: "schedule"`, so a client can label it.

The first firing makes the thread. Every later firing goes into it, so the person sees all firings in one place. Deleting a schedule keeps its thread.

A firing has no credential. It is allowed what the person's roles at creation are allowed under the deployment's policy of the day. A person who loses a role at the identity provider keeps their schedules until they delete them.

**A late firing fires once.** If the orchestrator was down while a schedule came due, it fires once on recovery and arms the first time after that moment. It never replays every missed slot. A missed `at` fires once, late.

A firing is at most once. If the message is refused (the person's allowance is spent, the agent is gone), the schedule has moved on and the next time is armed.

## The routes

| Route | Answer |
|---|---|
| `GET /api/schedules?agent=` | 200 `{limit, held, items}`, ordered by `id`; `agent` keeps one agent's |
| `POST /api/schedules` | 201 with the schedule (200 as the procedure `createSchedule`) |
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

The caller needs `thread.write` and `agent.invoke` over the agent, as for a message (403 otherwise). A person who holds 50 schedules gets **409 `too_many_schedules`**. A request that is not the JSON of the route is 400.

## The web screen

The web's **My schedules** page (in the account menu) lists a person's schedules and narrows them to one agent. It adds one from an agent, a prompt, and a cron with a zone or one instant. It deletes one after a confirmation. Each refusal appears beside its field, chosen by its `code` and `at`. A schedule with a thread links to it.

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

The thread labels a message that a schedule sent with a small **Scheduled** badge. The web reads `metadata["vymalo.origin"] = "schedule"` on the message's `TEXT_MESSAGE_START`. *Unverified*: the orchestrator's AG-UI projection does not write that member yet, so no real message is labelled until it does; the mock writes it.

For agents: [schedules](../../.agents/docs/api/schedules-v1.md).
