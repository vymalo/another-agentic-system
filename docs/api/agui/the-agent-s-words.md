# AG-UI binding: The agent's words

This page is part of [AG-UI binding](../agui.md).

## Outbound: log event → AG-UI (continued)

### The agent's words

What the agent says when it finishes or asks is its **answer**, so a chat shows it as an assistant
message and not as a detail of a status line (ADR 0012, status note of 2026-09-30). For an
`agent_status` `completed`, `input_required` or `auth_required` whose `detail` is not blank, the
projection emits, **before** the status activity and inside the open invocation:

`TEXT_MESSAGE_START{messageId:"st-<seq>", role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor"}}` →
`TEXT_MESSAGE_CONTENT{delta:detail}` → `TEXT_MESSAGE_END`

- The `vymalo.status` activity of those three statuses never carries `detail`.
- A `detail` equal (whitespace around it aside) to the **last final `agent_message` of the same
  invocation** is not said again: the agent already said it. The invocation is the one open when
  the status arrives; a new or reappearing invocation starts with nothing said.
- A text message still open (a partial) is closed first.
- `failed` is not an answer: its status activity keeps `detail`, and the run ends in `RUN_ERROR`
  as before. `working` keeps its `detail` too: it is a step, not an answer.
- The interrupt of an `input_required`/`auth_required` still carries the words as its `message`.

**What the words are for** ([ADR 0031](../../architecture/09-architecture-decisions.md)). An agent's text in a
turn is of two kinds: what it says while it works (the sentence before a tool call) and what the turn ends with. A2A
already tells them apart, by the status the text is stated on, and the adapter writes it down on the
`agent_message`: `purpose: "working"` for a `working` status, `purpose: "answer"` for `completed`, `input_required`
and `auth_required`. A plain A2A `Message` and the words of any other status say nothing (no member), and neither
does any log written before the field existed. The projection puts it on the message's `START`:

| `agent_message` | `TEXT_MESSAGE_START.metadata` |
|---|---|
| `purpose: "working"` | `{"vymalo.actor", "vymalo.purpose": "working"}` |
| `purpose: "answer"` | `{"vymalo.actor", "vymalo.purpose": "answer"}`, and `"vymalo.via": "turn_output"` when `via` is `turn_output` (the agent announced it with the [`turn_output` tool](../thread-tools-v1/the-tools-10.md#turn_output), below) |
| no `purpose` | `{"vymalo.actor"}`, as before |

- **A generic AG-UI client reads today's transcript**: the working sentences and the answer are all assistant
  messages, in order. A screen that knows the key can keep the answer in the conversation and put the working text with
  the steps. The web does: one answer per turn in the chat, the rest as notes among the steps in
  its Activity tab ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#the-answer-and-the-working-text)). The words stated on a status with no stream marker are the [status words](#the-agents-words) above, `st-<seq>`,
  and carry no purpose: an agent that does not state its reply as a stream gets the screen's fallback (in an ended turn
  the last text is the answer).
- **Reasoning is `REASONING_*`, not text** ([ADR 0044](../../architecture/09-architecture-decisions.md), 2026-10-05;
  amends the first draft, which rejected it: *a live text message cannot become a reasoning message after the fact, so a generic client
  would show both*). That objection was about text that turns out to be thinking; a model's reasoning is reasoning from its first
  piece, so it has its own events from the first frame and never appears as an assistant message. See [Reasoning](reasoning.md#reasoning).
- A message that is still open when a connection opens is told again with the same metadata.

**The announced answer** ([ADR 0031](../../architecture/09-architecture-decisions.md), amendment of 2026-10-02).
An agent that lists `thread-tools/v1` can say "this is my answer" before it is done, with the
[`turn_output`](../thread-tools-v1/the-tools-10.md#turn_output) tool. The log gets an `agent_message` with `purpose: "answer"` and
`via: "turn_output"`, and the message's `START` says both (`vymalo.purpose: "answer"`, `vymalo.via: "turn_output"`). The
rules a screen applies where it draws the turn:

1. **The answer of a turn is the last message marked `answer` in it** (a run, from the person's message to the agent's
   end or its question). A later `turn_output` **replaces** the answer: the log is append-only, so the earlier
   announcement stays in the stream, still marked `answer, turn_output`, and **is working text** by this rule. Nothing
   in the stream says that it was replaced; a client that ignores the rule shows both announcements, in order.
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

The goldens [`turn-output.agui.json`](../examples/agui/turn-output.agui.json) (a sentence before a tool call, a step, the
announced answer, the closing line as working text and the status that keeps it) and its log
[`turn-output.events.json`](../examples/turn-output.events.json) show it.

### Live text

The words of a reply that is still being written ([ADR 0027](../../architecture/09-architecture-decisions.md),
fed by the A2A extension `text-stream/v1`) are shown **while they are written**, and are in the log only once, final.
They travel as frames that are **not a fold of the log**: they are made per connection, beside the projection, by a
pure overlay (`LiveOverlay` of `orch-agui-projection`), and they never change what the projection says. A client that
ignores them still reads every reply, whole, when the log says it.

| What happened | Frames |
|---|---|
| A piece of reply `S` that starts at offset 0, with the invocation open | `TEXT_MESSAGE_START{messageId:S, role:"assistant", name:agentId, subagentRunId, metadata:{"vymalo.actor", "vymalo.live":{}}}` → `TEXT_MESSAGE_CONTENT{delta, subagentRunId, metadata:{"vymalo.live":{offset}}}` |
| A later piece of `S` | `TEXT_MESSAGE_CONTENT{delta: the part beyond what was said, metadata:{"vymalo.live":{offset}}}`. An overlap is trimmed, a piece that repeats what was said says nothing, and a gap is ignored until the text is sent again from offset 0 |
| The log's final `agent_message` with the id `S` (`S` open) | `TEXT_MESSAGE_CONTENT{delta: the rest, metadata:{"vymalo.live":{offset, final:true}}}` → `TEXT_MESSAGE_END{metadata:{"vymalo.live":{final:true}}}` with the event's `id:`. A final that does not start with what was said replaces it: `offset: 0`, the whole text |
| The same, when the log marked `S` **working text** (`purpose: "working"`) | The same frames, and the `END` says it: `TEXT_MESSAGE_END{metadata:{"vymalo.live":{final:true, purpose:"working"}}}`. The live message opened before anyone knew what its words were for; this is where a screen learns they were not the answer. An answer's `END` says nothing more than `final: true` |
| The stream gives up, another stream opens, or the invocation or the run closes first | `TEXT_MESSAGE_END{metadata:{"vymalo.live":{abandoned:true}}}`, before the frame that closes the invocation or the run. A reply the log says later under that id is said under `<id>~final` (an id is never reused on a stream) |

- **`offset`** is the number of UTF-16 code units already said before the delta (the unit of a browser's strings), so
  a client keeps `text.slice(0, offset) + delta` and an offset that is not the length of what it holds (a final that
  replaces it) is the only way text goes backwards. The pieces themselves are placed by **UTF-8 byte** offset on the
  way in, the unit the agent counts in.
- **Never a resume point.** A live frame has no `id:`, and one that is open does not hold back the `id:` of a log
  event: it is not in the log. A client that reconnects with its last `id:` is told the text so far again by the
  sender's refresh (within a second), or the final message, and the new connection starts from nothing: **a cut
  connection forgets its live messages**.
- **A message opens at its beginning.** Only a piece that starts at offset 0 and says something opens one, so a
  client that joins mid-stream sees nothing until the text comes round again (at most a second), and the final
  message is its fallback. A piece that arrives before the agent's invocation is open is held (at most 32, dropped
  when the run closes) and said after the event that opens it; one for a reply the log already said, or one that
  closed a moment ago, is late and is dropped. A reply stops growing on the screen at 256 KiB and the final message
  says the rest.
- **One stream at a time.** A second reply starting while one is open ends the first as given up: the agent's words
  before a tool call are persisted with their own id, so the first is normally in the log by then.
- **What a surface does.** It gives the overlay live text only once the log has been folded up to what it held when the
  connection opened (`App::thread_feed` yields no piece before that; `Connect::caught_up`), and, on a run response,
  only once the run is being written: a piece during the replay would be attributed to an old invocation. Both the run
  response and the connect stream carry live text; the pieces of other threads are never yielded.
  The golden is [`examples/stream.feed.json`](../examples/stream.feed.json) (a log and live pieces in the order a
  connection heard them, which no real run can pin down, so it is written by hand) and its stream
  [`agui/stream.agui.json`](../examples/agui/stream.agui.json): `START(msg-3, vymalo.live)`, three `CONTENT`
  (`offset` 0, 3, 10), then for the log's message `CONTENT ""` `{offset:18, final:true}` and `END{final:true}` with
  `id: 3`; the status that repeats the words says no more. The reference client reads it as one message, `msg-3`,
  with the whole text.
- **The web.** It reads a live frame the moment it arrives and keeps these words as drafts, out of its runtime (an
  unknown assistant message in `RunAgentInput.messages` is a 422); the log's message, in its group, becomes the one
  plain message the runtime reads, and a group it cannot tell whole (a final for a message this connection never saw
  start) is dropped and read again from the last `id:`. See [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#live-text).
