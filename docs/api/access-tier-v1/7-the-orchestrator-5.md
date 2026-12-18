# A2A extension: access tier (v1): 7. The orchestrator, part 5

Part 5 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

A tier that passes is stored **as sent** in the `user_message` event (`tier`, omitted when none), so an export shows it, and
projected as `TEXT_MESSAGE_START.metadata["vymalo.tier"]` so a reload and another tab show it. It is the tier the message was sent
under: the one named, the one decided for a message that named none, or the one inherited. A fork's first message and a message
sent while the agent works carry their own. The body of `POST /api/threads/{id}/fork` has `tier` for the first message and for an
edit, checked as a run's is (an edit that names none keeps the replaced message's).

Next: [part 6](7-the-orchestrator-6.md).
