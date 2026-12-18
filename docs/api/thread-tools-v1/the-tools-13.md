# A2A extension: thread tools (v1): The tools, part 13

Part 13 of [A2A extension: thread tools (v1): The tools](the-tools.md).

**What the rest of the turn becomes.** Once a turn has an announced answer nothing else it says is the answer
(a core rule, ADR 0031): a message of the turn is `purpose: working` whatever the adapter read off its status, and the words
of a `completed`, `input_required` or `auth_required` status that no message said become a `working` message
(`out-<jti>-words-<n>`) ahead of the status, which keeps them as its `detail`. Words that repeat the last words said are
not said again, so an agent whose `completed` carries the answer it announced says it once. A new message, a card's action
or a rework starts a new turn.

**Order.** The call comes by HTTP, the agent's other words by its A2A stream: a sentence stated just before the call may be
logged after the announcement (it is working text either way). An agent finishes only after the tool has answered, so the
announcement is before its closing words.

Next: [part 14](the-tools-14.md).
