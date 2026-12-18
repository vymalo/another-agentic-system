# AG-UI binding: The agent's words (5 of 11)

[All parts](../the-agent-s-words.md)

2. **A turn that has an announced answer has no other.** The core writes everything else the agent says in that turn as
   `purpose: "working"` (a stated stream on a status that ends the turn, an unmarked `Message`), so the screen's fallback
   of ADR 0031 (the last unmarked text of an ended turn is the answer) is not needed for it. An announced answer wins
   over the fallback.

3. **The status words are not said as an answer.** The words of a `completed`, `input_required` or `auth_required`
   status that no message said are written by the core as an `agent_message` `purpose: "working"` (id
   `out-<jti>-words-<n>`) ahead of the status, so this projection finds them said and emits no `st-<seq>` message for
   them: the closing line is a `working` message, kept and reachable, and the `st-<seq>` rule above applies only to a turn
   that announced nothing. The status keeps the words as its `detail` for the interrupt (`int-<seq>`, whose `message` is
   still the question). Words that repeat the last words said are not said again.

4. **An announcement is not streamed.** It arrives whole, in one message (`START`, `CONTENT`, `END`), never as a live
   draft. The agent's streamed text of the same turn is working text.
