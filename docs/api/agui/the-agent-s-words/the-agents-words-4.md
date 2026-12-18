# AG-UI binding: The agent's words (4 of 11)

[All parts](../the-agent-s-words.md)

- A message that is still open when a connection opens is told again with the same metadata.

**The announced answer** ([ADR 0031](../../../architecture/09-architecture-decisions.md), amendment of 2026-10-02).
An agent that lists `thread-tools/v1` can say "this is my answer" before it is done, with the
[`turn_output`](../../thread-tools-v1/the-tools.md#turn_output) tool. The log gets an `agent_message` with `purpose: "answer"` and
`via: "turn_output"`, and the message's `START` says both (`vymalo.purpose: "answer"`, `vymalo.via: "turn_output"`). The
rules a screen applies where it draws the turn:

1. **The answer of a turn is the last message marked `answer` in it** (a run, from the person's message to the agent's
   end or its question). A later `turn_output` **replaces** the answer: the log is append-only, so the earlier
   announcement stays in the stream, still marked `answer, turn_output`, and **is working text** by this rule. Nothing
   in the stream says that it was replaced; a client that ignores the rule shows both announcements, in order.
