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

A team thread's log holds ten event kinds: `team_formed`, `team_member_added`, `team_member_removed`, `turn_started`, `turn_finished`, `handoff_proposed`, `handoff_decided`, `fan_in`, `team_capped` and `team_checkpoint`. The `data` of each is the fields of the core's `TeamEvent` variant of the same meaning, in camelCase and without its tag. `team_formed` holds the lead and the members, a copy of the preset's. It does not hold the cap, the approval mode or the checkpoint rules. Nothing writes these events yet, and no route reads them.

The store keeps one A2A binding per member of a thread. It names the agent, the context, the task and the task state. The context is the one the agent assigned, adopted once. Two members of a thread never hold one context.

## The push

At the start of a turn the orchestrator tells a member what it missed (`orch_core::build_team_push`, pure). This is a rule of the core, not a route: a client sees it only as the text a member receives.

- **What.** Final messages, hand-off notes, fan-in results and checkpoint reasons, and changes of the brief. Nothing else.
- **Order and cursor.** Entries come oldest first, after the member's `delivered_through` cursor, never twice and never the member's own. The brief is whole on the first turn; later turns carry only its changes. A member with `history: orchestrator-sends` is told the history on every turn instead.
- **Labels.** Each entry starts with its author: `person`, `team` or `@member`, then `[note]`, `[result]`, `[checkpoint]` or `[brief]` for anything but a plain message. The core writes the label, never the text. Every line of a text after its first is indented by two spaces, and every other way of ending a line becomes a newline first, so no line of a text reads as a label or closes the fence.
- **Budget.** The push never costs more than `pushTokens`, under the deployment's ceiling. A token is estimated as a quarter of a byte, rounded up. Over it, no model is asked. Notes and results stay whole (16 KiB at most), so do the 8 newest entries. Each older entry becomes one line of at most 400 characters, and a pointer names `read_thread`. If that is still over, the oldest lines go first, then the oldest whole entries, and the last note is cut.
- **Live state.** The push ends with one line of at most 1 KiB: who runs, the hand-offs spent and what waits.
- **Retry.** When an agent refuses a turn for its context length, the orchestrator tries once more at half the budget.

## The web

The web's **My teams** page (in the account menu, at `/teams`) lists a person's presets with their title, name, lead and member count. It deletes one after a confirmation, at the revision it read.

It also makes and edits a preset in a form, offered when `getConfig` has `teams`, whose constants the form shows. The form has every field of a preset. Each member has an agent, name, role, release and history. The rest are the lead, charter, approval, pause rules, cap, history budget and summary. It checks only that a number is a whole number. Every other refusal is the server's, shown beside the field its `at` names. A save is `POST`, or `PUT` at the revision the form was opened at. A 409 `stale_revision` keeps what was typed and offers the current version; it is never sent again with a newer revision.

The web's mock server (`web/mock/teams.ts`) holds the same rules and serves `teams` in `getConfig`. A test sets it with `POST /__mock/teams`, and `web/e2e/team.spec.ts` runs the page against it.

The picker at a new chat is not built yet.
