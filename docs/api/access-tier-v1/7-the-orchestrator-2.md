# A2A extension: access tier (v1): 7. The orchestrator, part 2

Part 2 of [A2A extension: access tier (v1): 7. The orchestrator](7-the-orchestrator.md).

A tier is **never silently dropped**. The web only offers what the card honours, so the second refusal happens through the API,
or when a card changed between the list and the send. Ignoring the choice would run the agent under its default, perhaps `auto`,
for a person who asked for `plan`. A run that has no message to put it on (a cancel, an attach) is checked for its
shape (400) and the member is ignored with a warning; an A2UI action names no tier and continues the job's.

**A message that names none.** One place decides what a message is sent under (`App::resolve_tier`), for a first message, a
follow-up, a fork's first message, an edit and an action:

Next: [part 3](7-the-orchestrator-3.md).
