# The cards of a team in the web

Both cards are drawn in the run that first said them. The run of an answer draws nothing of its own. The member's text is plain text, cut after 600 characters with "Show all".

## The hand-off card

While it waits, the owner has four buttons. Each calls `decideHandoff` with the card's number.

- **Approve** and **Stop** send the answer as it is.
- **Edit** opens the note, which starts as the member's. It is 8 KiB at most and not blank.
- **Redirect** offers the members of the team as checkboxes, from the `vymalo.team` card. It leaves out the member that handed off, and shows each member's role as text. Until that card is said, the field takes member names as text, separated by commas.

The card counts down `autoAfter` and `expiresAfter` from the `at` of the proposing card. The count is words only: the orchestrator's timer decides, and the card changes when the stream says so.

A refusal is said in words beside the card. A hand-off that no longer waits says how it ended. A reader of a shared thread sees no button.

## The checkpoint card

The owner has one button, Continue: a call of `decideCheckpoint` with the card's number. It starts no turn. An answered or replaced card says how it ended. A reader of a shared thread sees no button.

## The member of a turn

The header of each turn names the member, then the agent: `planner · mock-team-planner`. The member comes from `vymalo.member` in the metadata of the turn's `SUBAGENT_STARTED` ([team frame](../team-frame-v1/member-of-a-message.md)). A turn with no member, and any thread that is no team's, shows the agent's name.

## A member that failed

A turn that failed with a reason shows "@name couldn't finish", then "@name said:" and the reason as a quote. It is plain text, and a long one is behind "Show details". With no reason, nothing is added.

## Not drawn yet

- Adding or removing a member of a running team: no route does it.
