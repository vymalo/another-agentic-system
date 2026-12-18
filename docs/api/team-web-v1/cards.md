# The cards of a team in the web

Both cards are drawn in the run that first said them. The run of an answer draws nothing of its own. The member's text is plain text, cut after 600 characters with "Show all".

## The hand-off card

While it waits, the owner has four buttons. Each calls `decideHandoff` with the card's number.

- **Approve** and **Stop** send the answer as it is.
- **Edit** opens the note, which starts as the member's. It is 8 KiB at most and not blank.
- **Redirect** takes member names, each once.

The card counts down `autoAfter` and `expiresAfter` from the `at` of the proposing card. The count is words only: the orchestrator's timer decides, and the card changes when the stream says so.

A refusal is said in words beside the card. A hand-off that no longer waits says how it ended. A reader of a shared thread sees no button.

## The checkpoint card

The owner has one button, Continue: a call of `decideCheckpoint` with the card's number. It starts no turn. An answered or replaced card says how it ended. A reader of a shared thread sees no button.

## The member of a turn

The header of each turn names the member, then the agent: `planner · mock-team-planner`. The member comes from `vymalo.member` in the metadata of the turn's `SUBAGENT_STARTED` ([team frame](../team-frame-v1/member-of-a-message.md)). A turn with no member, and any thread that is no team's, shows the agent's name.

## Not drawn yet

- The `vymalo.team` card: the redirect field takes member names as text.
- Adding or removing a member of a running team: no route does it.
