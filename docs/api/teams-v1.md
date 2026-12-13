# A person's team presets (v1)

- **Status:** contract written 2026-11-24 for [ADR 0074](../architecture/09-architecture-decisions.md) (decision 13), slice T3c. It describes what the
  orchestrator does. *Verified 2026-11-24*: the Rust API tests `teams.rs` (every answer is validated against [`chat.cstack`](../../orchestrator/schema/chat.cstack)) pass on the
  in-memory stack. *Unverified*: a client other than those tests, and the Postgres store behind the API in a deployed stack.
- **What it covers:** the five routes `listTeams`, `createTeam`, `getTeam`, `replaceTeam` and `deleteTeam` (`/api/teams`) and `teams` in `getConfig`. A
  team that a preset starts, and the thread's own members routes, are not here (slice T3d).
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

A preset is a saved team. It is **its owner's alone**: nobody lists, reads, replaces or deletes another person's, and `admin` has no way in. A preset
that is not the caller's is a 404, the answer for an id that never existed. No event of a thread's log records a preset: a thread that a preset started
keeps a copy, never a reference, so deleting a preset changes no conversation.

## Constants

Also served as `teams` in `getConfig`; a client reads them there and offers no preset when `teams` is absent.

| Name | Value | Meaning |
|---|---|---|
| `limit` | 50 | the most presets one person holds |
| `minMembers`, `maxMembers` | 2, 8 | the members of a team |
| `maxCharterBytes` | 4096 | the longest `charter`, in UTF-8 bytes |
| `minMaxHandoffs`, `maxMaxHandoffs` | 6, 20 | the range of `maxHandoffs`; `defaultMaxHandoffs` is what a client sends when the person picks none |
| `minPushTokens`, `maxPushTokens` | 4000, 100000 | the range of `pushTokens`; `defaultPushTokens` likewise |

The page size of `listTeams` is its own `limit` (50).

## A preset

`TeamInput` ([`chat.cstack`](../../orchestrator/schema/chat.cstack)) has these members. `name` (`^[a-z0-9][a-z0-9-]{0,31}$`, unique for the caller). `title` (1 to 120 characters, no controls or
edge spaces). `lead` (the **name** of a member: two members may be the same agent, so an agent id would not say who leads). Then `members`, `charter`,
`maxHandoffs`, `handoffApproval` (`"ask"`, `"auto"` or `{"after": {"seconds": 5..600}}`, default `"ask"`). Then `checkpoints` (`after`: member names;
`beforePullRequest`), `pushTokens` and `summary`. **Zero is not "the default"**: `maxHandoffs: 0` is `bad_max_handoffs`. A member is `name` (as a team's
member name), `target` (`agentId`, optional `release`), `role` (at most 280 characters) and `history` (`agent-keeps`, the default, or
`orchestrator-sends`). A preset read back is the input, `id` (`t-` and 12 of `a-z0-9`), `revision` and `updatedAt`.

## The agents

**Every member's agent MUST be one the caller may use**: the caller's roles grant `agent.invoke` over it and its audience
([ADR 0045](../architecture/09-architecture-decisions.md)) leaves them in. Otherwise the save is **422 `member_agent_refused`** with `at: members.<i>.agentId`.
The answer is the same for an agent the audience shuts out and for one nobody lists, and it never names the agent. The check runs on every save,
a replace included.

## The routes

| Route | Answer |
|---|---|
| `GET /api/teams?cursor=` | 200 `{limit, held, items, nextCursor?}`; items are summaries (`id`, `name`, `title`, `lead`, `memberCount`, `revision`, `updatedAt`), ordered by `id` |
| `POST /api/teams` | 201 with the preset |
| `GET /api/teams/{id}` | 200 |
| `PUT /api/teams/{id}` | 200: the body is `TeamInput` and `revision`; **the whole preset is replaced**; a body that changes nothing writes nothing and keeps the revision |
| `DELETE /api/teams/{id}?revision=` | 204; with `revision`, only if the preset is still at it |

Every answer, the problems included, is `Cache-Control: no-store`.

## The order of the checks

401, 403 `no_access` (the caller's roles grant nothing), 415 (the body is `application/json`), the shape (400 `bad_request`, in fixed words that quote
nothing), then for a replace 404 and 409 `stale_revision`, then the values (400 with a `code` and `at`), the agents (422), and last the store (409
`name_taken`, then `too_many_teams`). A bad id or cursor is 400 (`bad_request`, `bad_cursor`).

## The rules a save is refused by

400, with `code` and `at` (`name`, `title`, `charter`, `members`, `lead`, `maxHandoffs`, `handoffApproval`, `checkpoints`, `pushTokens`; for a member
`members.<i>` or `members.<i>.<field>`): `bad_name`, `bad_title`, `bad_charter`, `bad_members` (the count, or a name twice), `bad_member_name`,
`bad_member_role`, `bad_member_agent`, `bad_member_release`, `bad_lead`, `bad_max_handoffs`, `bad_handoff_approval`, `bad_checkpoint` and
`bad_push_tokens`. They are `orch_core::TeamPreset::new` (`orchestrator/crates/core/src/team/presets.rs`); a problem never holds a word of the preset.

## Writes and revisions

A `revision` is a number of one sequence, **never given twice**, a delete included. A write that names a revision the preset is no longer at is **409
`stale_revision`**: read it again. A deleted preset stays deleted. Creating is `POST` only.

## The log and the bindings of a team thread

A team thread's log holds ten event kinds: `team_formed`, `team_member_added`, `team_member_removed`, `turn_started`, `turn_finished`, `handoff_proposed`, `handoff_decided`, `fan_in`, `team_capped` and `team_checkpoint`. The `data` of each is the fields of the core's `TeamEvent` variant of the same meaning, in camelCase and without its tag. `team_formed` holds the lead and the members, a copy of the preset's, and may hold `maxHandoffs` and `handoffApproval`. Without them a replay uses the default cap and `ask`. It never holds the checkpoint rules. `handoff_proposed` also holds the hand-off's `proposal` number and the member's `note`, and `handoff_decided` is what a person's answer writes ([Answering a hand-off](#answering-a-hand-off)). A fanned-out member's `turn_finished` may also hold its `result` (at most 16 KiB, ending in `…` when cut) and the `handoff` it asked for, `{to, note}`. Every kind is the owner's alone: a reader of a shared thread sees them inert.

The store keeps one A2A binding per member of a thread. It names the agent, the context, the task and the task state. The context is the one the agent assigned, adopted once. Two members of a thread never hold one context.

## Answering a hand-off

A member's hand-off waits for the person unless the preset says `after` or `auto`. **Only the thread's owner answers it.** Anyone else, an administrator and the reader of a shared thread included, gets the 404 of a thread that is not theirs.

The procedure is `decideHandoff(threadId, proposal, body)`. `proposal` is the number of the hand-off, from 1, which the `vymalo.handoff` card and the `handoff_proposed` event carry. The body is `{decision, note?, to?}`:

| `decision` | Also | The hand-off |
|---|---|---|
| `approve` | nothing | goes to the members it named, with the member's note |
| `edit` | `note`, not blank, at most 8 KiB | goes with the person's note in place of the member's |
| `redirect` | `to`, member names, each once, not the proposer | goes to these members instead |
| `stop` | nothing | does not go, and the floor is the person's |

The answer is 200 with `{proposal, decision, to, capped}`. `to` lists the members that get the hand-off now, and none for `stop`. `capped` is true when a redirect to more members went over `maxHandoffs`: nothing is routed, and the core writes `team_capped` after the decision. Nothing in a body can name an access tier. A hand-off never raises the tier of the message that started the chain.

| Status and `code` | Meaning |
|---|---|
| 400 | An answer a person cannot give (`auto`, `expired`), a note with `approve` or `stop`, members with anything but `redirect`, a blank or over-long note, or a number that is not a number. The problem quotes none of the words sent |
| 404 | The thread is not the caller's, or does not exist |
| 422 `not_team_thread` | The thread has no team |
| 422 `bad_redirect` | `to` is empty, names a member twice, a stranger, or the proposer |
| 409 `no_pending_handoff` | No hand-off waits: it was answered, it expired, or a message of the person ended it |
| 409 `stale_handoff` | `proposal` is not the hand-off that waits, or an answer or a timer won the race. Read the thread again |

**What is written.** One `handoff_decided{decision}` event by the caller, as one commit with the idempotency key `handoff-decided:<n>`. Whoever decides hand-off `n` first, the person or a timer, wins, and the other gets `stale_handoff`. A refusal (`stop`) is logged like an approval. A person's note is data in the log, never in a metric or a log line.

**What a client sees.** The `vymalo.handoff` card and the interrupt with reason `handoff` ([the AG-UI binding](agui/outbound-log-event-ag-ui-continued-2.md)). **The note is the member's text.** A client shows it as plain text, never as markup, a link or something to run, and the buttons are its own. The interrupt's words hold member names only. A hand-off that no longer waits stays a card that says how it ended.

**Not built yet.** A decision does not start the members' turns. The web draws no card yet.

## Writing a hand-off

When a member's turn ends, the orchestrator writes it in one commit under the key `team-turn:<member>:<turn>` (`App::end_team_turn`). No route serves this: the dispatcher calls it, never a person. Notes and results live in the log, in no other table.

- **A turn in a fan-out** writes `turn_finished` with its `result` and any `handoff` it asked for. That request is told to the member that fans in, as part of the result. It is never proposed.
- **Any other completed turn** that called `hand_off`, or whose last line begins with `@member`, writes `turn_finished` and then `handoff_proposed`. The event holds the number, the note and the timers' seconds. The tool wins over the line. The thread blocks. Under `auto` the system also writes `handoff_decided{auto}`.
- **Over `maxHandoffs`** the core writes `team_capped` and no proposal.
- **No hand-off** is written for a failed or stopped turn. None is written for a name that is no member, for the member itself, or for a note over 8 KiB. The floor is the person's.
- **A turn that does not run** writes nothing: a turn that ended, or was written already, is 409 `turn_not_running` inside the orchestrator.

The count starts again at each `user_message`. A person's own fan-out is not in the log, so the writer does not know it.

**A hand-off carries no tier.** Neither the event nor the writer's input has a field for one, so the member that receives it runs at the tier the thread has. Nothing here starts a turn or writes `fan_in`: that comes in the last slice.

## The timers of a hand-off

The commit that writes `handoff_proposed` arms its timers as inbox rows: `HandoffExpiry` `expiresAfter` seconds out, and `HandoffAuto` `autoAfter` seconds out when the preset says `after`. Under `auto` the proposal is decided in the same commit, so none is armed.

**The log decides; a timer is only a wake-up.** It holds a proposal number. When it fires, the orchestrator replays the team's log and asks whether that proposal still waits.

- **It waits.** The system writes `handoff_decided{auto}` or `{expired}` under the key `handoff-decided:<n>`, the key of a person's answer. The thread stays blocked, and after an expiry the floor is the person's. Nothing is routed yet.
- **It does not wait.** The person answered, the other timer decided, a message of the person ended it, or a later proposal replaced it. The timer is stale: its row is finished and nothing is written.

So a person's answer cancels both timers, and two replicas, a restart or a redelivery write one decision. The expiry is 30 minutes; the key `teams.approvalExpiry` is not built.

## The push

At the start of a turn the orchestrator tells a member what it missed (`orch_core::build_team_push`, pure). This is a rule of the core, not a route: a client sees it only as the text a member receives.

- **What.** Final messages, hand-off notes, fan-in results and checkpoint reasons, and changes of the brief. Nothing else.
- **Order and cursor.** Entries come oldest first, after the member's `delivered_through` cursor, never twice and never the member's own. The brief is whole on the first turn; later turns carry only its changes. A member with `history: orchestrator-sends` is told the history on every turn instead.
- **Labels.** Each entry starts with its author: `person`, `team` or `@member`, then `[note]`, `[result]`, `[checkpoint]` or `[brief]` for anything but a plain message. The core writes the label, never the text. Every line of a text after its first gets two spaces of indent. Every other way of ending a line becomes a newline first. So no line of a text reads as a label or closes the fence.
- **Budget.** The push never costs more than `pushTokens`, under the deployment's ceiling. A token is estimated as a quarter of a byte, rounded up. Over it, no model is asked. Notes and results stay whole (16 KiB at most), so do the 8 newest entries. Each older entry becomes one line of at most 400 characters, and a pointer names `read_thread`. If that is still over, the oldest lines go first, then the oldest whole entries, and the last note is cut.
- **Live state.** The push ends with one line of at most 1 KiB: who runs, the hand-offs spent and what waits.
- **Retry.** When an agent refuses a turn for its context length, the orchestrator tries once more at half the budget.

## The web

The web's **My teams** page (in the account menu, at `/teams`) lists a person's presets with their title, name, lead and member count. It deletes one after a confirmation, at the revision it read.

It also makes and edits a preset in a form, offered when `getConfig` has `teams`, whose constants the form shows. The form has every field of a preset. Each member has an agent, name, role, release and history. The rest are the lead, charter, approval, pause rules, cap, history budget and summary. It checks only that a number is a whole number. Every other refusal is the server's, shown beside the field its `at` names. A save is `POST`, or `PUT` at the revision the form was opened at. A 409 `stale_revision` keeps what was typed and offers the current version; it is never sent again with a newer revision.

The web's mock server (`web/mock/teams.ts`) holds the same rules and serves `teams` in `getConfig`. A test sets it with `POST /__mock/teams`, and `web/e2e/team.spec.ts` runs the page against it.

The picker at a new chat is not built yet.
