# The web of a team (v1)

- **Status:** written for [ADR 0074](../architecture/09-architecture-decisions.md), slice T8. *Verified*: the web's Vitest tests and its mock server.
- **Covers:** the team pages of the web, for the routes and frames of [Teams](teams-v1.md), [Hand-offs](team-handoffs-v1.md) and [Checkpoints](team-checkpoints-v1.md).

## My teams

The **My teams** page (account menu, `/teams`) lists a person's presets with title, name, lead and member count. It deletes one after a confirmation, at the revision it read.

A form makes and edits a preset, offered when `getConfig` has `teams`. It checks only that a number is whole. Every other refusal is the server's, shown beside the field its `at` names.

A save is `POST`, or `PUT` at the revision the form opened at. A 409 `stale_revision` keeps what was typed and offers the current version. It is never sent again with a newer revision.

## The picker at a new chat

A chip in the box's toolbar, drawn only while `getConfig` has `teams` and `listTeams` gave at least one preset. It offers "No team" and each preset by title, with lead and member count.

A chosen preset rides the run that creates the thread as `forwardedProps["vymalo.team"]` ([forming a team](team-dispatch-v1.md#forming-a-team)). The thread is the lead's, whatever the agent menu names. The choice goes if the person deletes the preset meanwhile.

## More

- [The cards: hand-off, checkpoint, member of a turn, and what is not drawn](team-web-v1/cards.md)
- [The mock server](team-web-v1/mock.md)
