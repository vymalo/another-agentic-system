# Reasoning: replay, input, offsets and lanes

- **Replay.** A reconnect, a run attach and an export say the reasoning from the log, once, whole, as the five events. No live piece is replayed; a reasoning that was only ever live (the agent gave up) is not in a replay.
- **The input side.** A client that sends its history back sends the reasoning too (AG-UI: reasoning messages are meant to be sent back), under the id the thread said it with. It is reconciled by id and ignored, as every message of the log is. A reasoning message the thread never said is a new non-user message: **422**. The orchestrator never sends the log's reasoning to an agent.
- **A shared thread.** A reader gets `agent_reasoning` only where it gets step inputs and outputs (`sharing.public.stepIo`, [shared threads](../share/shared-thread.md)); otherwise it is inert.
- **`offset`** is in UTF-16 code units, as live text's. Pieces older than the log's reasoning, or for an id the log already said, are late and dropped. At most 32 pieces wait for the invocation to open; a reasoning stops growing at the live-text cap and the log says the rest.
- **The two lanes are independent.** A reasoning whose log event has not arrived can be open while the words of the turn have begun: both are open on the wire at once. A client must not assume the span is closed when a text message opens; the web closes its block by itself when the log's text comes.
- **The web** reads the live frames as drafts and the log's as the runtime's reasoning part, and draws one closed "Thinking" block above the turn's words.
