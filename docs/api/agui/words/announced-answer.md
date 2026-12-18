# The announced answer

An agent that lists `thread-tools/v1` can say "this is my answer" before it is done with the [`turn_output`](../../thread-tools-v1/turn-output.md) tool (ADR 0031). The log gets an `agent_message` with `purpose: "answer"` and `via: "turn_output"`, and its `START` says both. Rules a screen applies where it draws the turn:

1. **The answer of a turn is the last message marked `answer` in it** (a run, from the person's message to the agent's end or question). A later `turn_output` **replaces** it. The log is append-only: the earlier announcement stays in the stream, still marked `answer, turn_output`, and **is working text** by this rule.
2. **A turn with an announced answer has no other.** The core writes everything else the agent says in that turn as `purpose: "working"`. An announced answer wins over the fallback of ADR 0031 (the last unmarked text of an ended turn is the answer).
3. **The status words are not said as an answer.** The words of a `completed`, `input_required` or `auth_required` status that no message said are written by the core ahead of the status. They are an `agent_message` with `purpose: "working"` (id `out-<jti>-words-<n>`). No `st-<seq>` message is emitted for them: the closing line is a kept `working` message. `st-<seq>` applies only to a turn that announced nothing. The status keeps the words as its `detail` for the interrupt (`int-<seq>`, whose `message` is still the question).
4. **An announcement is not streamed.** It arrives whole (`START`, `CONTENT`, `END`), never as a live draft.

