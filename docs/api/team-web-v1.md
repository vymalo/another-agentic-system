# The web of a team (v1)

- **Status:** written 2026-12-14 for [ADR 0074](../architecture/09-architecture-decisions.md), slice T8. It describes what the web does with the routes and frames of [Teams](teams-v1.md), [Hand-offs](team-handoffs-v1.md) and [Checkpoints](team-checkpoints-v1.md). *Verified 2026-12-14*: the web's Vitest tests (components, the agent's fold of the cards, the mock) and its mock server. *Verified 2026-12-16*: the member of a turn, by a Vitest test against the mock. *Unverified*: a browser run of the Playwright spec `web/e2e/team-cards.spec.ts` against a real orchestrator, and a team that real agents run.
- **What it covers:** the team pages of the web. They are the picker at a new chat, the hand-off card and the checkpoint card. It also says the member of each turn and what is not drawn yet.
- **Words:** MUST, SHOULD and MAY are used as in RFC 2119.

## My teams

The web's **My teams** page (in the account menu, at `/teams`) lists a person's presets with their title, name, lead and member count. It deletes one after a confirmation, at the revision it read.

It also makes and edits a preset in a form, offered when `getConfig` has `teams`, whose constants the form shows. The form has every field of a preset. Each member has an agent, name, role, release and history. The rest are the lead, charter, approval, pause rules, cap, history budget and summary. It checks only that a number is a whole number. Every other refusal is the server's, shown beside the field its `at` names. A save is `POST`, or `PUT` at the revision the form was opened at. A 409 `stale_revision` keeps what was typed and offers the current version; it is never sent again with a newer revision.

The web's mock server (`web/mock/teams.ts`) holds the same rules and serves `teams` in `getConfig`. A test sets it with `POST /__mock/teams`, and `web/e2e/team.spec.ts` runs the page against it.

`POST /__mock/team-thread` seeds a team thread with a hand-off or a checkpoint that waits. The mock applies `decideHandoff` and `decideCheckpoint` to its log as the orchestrator does. A run that carries `vymalo.team` forms the team from the preset (`web/mock/team-start.ts`). `web/e2e/team-cards.spec.ts` runs the cards and the picker against it.

## The picker at a new chat

It is a chip in the box's toolbar. It is drawn only while `getConfig` has `teams` and `listTeams` gave the person at least one preset. For a person with none, nothing is drawn.

It offers "No team" and each preset by title, with its lead and member count. A chosen preset rides the run that creates the thread as `forwardedProps["vymalo.team"]` ([Running a team's turns](team-dispatch-v1.md#forming-a-team)), and nothing otherwise. The thread is the lead's, whatever agent the agent menu names. The choice goes if the person deletes the preset meanwhile.

## The hand-off card

The web draws the card in the run that first said it. It reads the card's newest state from the thread, so the run of an answer draws nothing of its own. The member's note is plain text, cut after 600 characters with "Show all".

While the card waits, the owner has four buttons. Each calls `decideHandoff` with the card's number.

- **Approve** and **Stop** send the answer as it is.
- **Edit** opens the note, which starts as the member's. It is 8 KiB at most and not blank.
- **Redirect** takes member names, each once.

The card counts down `autoAfter` and `expiresAfter` from the `at` of the card that proposed the hand-off. The count is words only. The timer of the orchestrator decides, and the card changes when the stream says it did.

A refusal is said in words beside the card. A hand-off that no longer waits says how it ended, with no button. A reader of a shared thread sees the card with no button.

## The checkpoint card

The web draws this card as it draws the hand-off card, in the run that first said it. The member's reason is plain text. The owner has one button, Continue, a call of `decideCheckpoint` with the card's number. It starts no turn.

An answered or replaced card says how it ended. A reader of a shared thread sees no button.

## The member of a turn

In a team's thread, the header of each turn names the member whose turn it is, then the agent that ran it: `planner · mock-team-planner`. The member comes from `vymalo.member` in the metadata of the turn's `SUBAGENT_STARTED` ([Team frame](team-frame-v1.md#the-member-of-a-message)). The web puts it in the turn's actor marker, and draws it as plain text. A turn with no member, and every thread that is no team's, shows the agent's name as before.

## Not drawn yet

- **The `vymalo.team` card.** The web does not read the list of members, so the redirect field of a hand-off takes member names as text.
- **Adding or removing a member of a running team.** No route changes the members of a thread.
