# AG-UI binding: Reasoning

This page is part of [AG-UI binding](../agui.md).

## Outbound: log event → AG-UI (continued)

### Reasoning

What the agent's model *thought* before it answered ([ADR 0044](../../architecture/09-architecture-decisions.md),
fed by the `kind: "reasoning"` chunks of [`text-stream/v1`](../text-stream-v1/6-reasoning.md#6-reasoning)). The log holds it **once**, as an
`agent_reasoning` event (at most 32 KiB, `truncated` when cut), and AG-UI says it with the protocol's own reasoning events, which
the reference client reads as a message of `role: "reasoning"` (verified 2026-10-05: <https://docs.ag-ui.com/concepts/reasoning> and
`@ag-ui/client` 1.0.0, `tools/agui-conformance`). It is **not** an assistant message, not the answer, not working text and not what a fork
continues; it settles nothing.

**From the log** (the projection), in this order, inside the open invocation and **before** the text message of the turn (the agent
ends its reasoning stream before its words begin):

`REASONING_START{messageId, subagentRunId, metadata:{"vymalo.actor"}}` → `REASONING_MESSAGE_START{messageId, role:"reasoning"}` →
`REASONING_MESSAGE_CONTENT{messageId, delta: text}` → `REASONING_MESSAGE_END{messageId}` → `REASONING_END{messageId}`

An open text message is closed first (a reasoning span never opens inside one). A cut reasoning ends with the line
`[the rest of the reasoning was not kept]`, so a generic client shows that it was cut. The event's `id:` is on the last of the five.

**While it is written** (the overlay, a lane of its own beside [live text](the-agent-s-words.md#live-text), same rules, never a resume point):

| What happened | Frames |
|---|---|
| A piece of reasoning `R` at offset 0, the invocation open | `REASONING_START{messageId:R, subagentRunId, metadata:{"vymalo.actor", "vymalo.live":{}}}` → `REASONING_MESSAGE_START{role:"reasoning", metadata:{"vymalo.live":{}}}` → `REASONING_MESSAGE_CONTENT{delta, metadata:{"vymalo.live":{offset}}}` |
| A later piece of `R` | `REASONING_MESSAGE_CONTENT{delta: the part beyond what was said, metadata:{"vymalo.live":{offset}}}` (an overlap is trimmed, a gap is ignored until the text is sent again from offset 0) |
| The log's `agent_reasoning` with the id `R` (`R` open) | **Continues it**: its two `START`s are dropped, `REASONING_MESSAGE_CONTENT{delta: the rest, metadata:{"vymalo.live":{offset, final:true}}}` (a text that does not start with what was said replaces it: `offset: 0`, the whole text) → `REASONING_MESSAGE_END{metadata:{"vymalo.live":{final:true}}}` → `REASONING_END{metadata:{"vymalo.live":{final:true}}}` with the event's `id:` |
| The stream gives up, another reasoning opens, or the invocation or the run closes first | `REASONING_MESSAGE_END` and `REASONING_END`, both `{"vymalo.live":{abandoned:true}}`, before the frame that closes the invocation or the run. The log's reasoning for that id is said later under `<id>~final` |

- **`offset`** is in UTF-16 code units, as live text's. Pieces older than the log's reasoning, or for an id the log already said, are late and dropped. At most
  32 pieces wait for the invocation to open, as live text's do; a reasoning stops growing on the screen at the same cap, and the log says the rest (up to its bound).
- **The two lanes are independent.** A reasoning whose log event has not arrived can be open while the words of the turn have begun: both are open on the wire
  at once (the agent ended the reasoning stream, but its whole text is not yet in the log). A client must not assume the span is closed when a text message
  opens; the web closes its block by itself when the log's text comes.
- **Replay.** A reconnect, a run attach and an export say the reasoning from the log, once, whole, as the five events; no live piece is replayed. A reasoning that
  was only ever live (the agent gave up, no log event) is not in a replay.
- **A shared thread.** A reader is given `agent_reasoning` only where it is given step inputs and outputs (`sharing.public.stepIo` for a public reader, [Reading a shared thread](reading-a-shared-thread.md#reading-a-shared-thread)); otherwise the event is inert for it.
- **The input side.** A client that sends its history back sends the reasoning it was shown too (AG-UI: reasoning messages are meant to be sent back, <https://docs.ag-ui.com/concepts/reasoning>, read 2026-10-05), under the id the thread said it with. That id is one the thread holds, so it is
  reconciled by id and ignored, as every message of the log is; a reasoning message the thread never said is a new non-user message, **422**. The orchestrator never sends the log's reasoning to an agent.
- **Goldens:** [`reasoning.events.json`](../examples/reasoning.events.json) → [`agui/reasoning.agui.json`](../examples/agui/reasoning.agui.json) (the log's reasoning, five events before the reply) and
  [`reasoning-live.feed.json`](../examples/reasoning-live.feed.json) → [`agui/reasoning-live.agui.json`](../examples/agui/reasoning-live.agui.json) (three live pieces, continued by the log's reasoning, then the reply's live pieces);
  the reference client reads both (`tools/agui-conformance`) as a message of `role: "reasoning"`. The cut note, a duplicate, a given-up reasoning (`~final`) and the order against text are held by the tests of `orch-agui-projection` (`tests/live.rs`, `tests/golden.rs`).
- **The web** ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#thinking)) reads the live frames as drafts and the log's as the runtime's reasoning part, and draws one closed "Thinking" block above the turn's words.

### When: `at`

Every `vymalo.*` activity (`status`, `artifact`, `error`, `action`, `check`, `ci`, `rework`, `job`, `step`)
carries `at`, the time of its log event (RFC 3339, as `Event.at`), so a client can show when a step
happened without the log. `a2ui-surface` is not ours and has none.

### Typed artifacts

The projection reads each artifact the way the core's gate does (`orch_core::recognise_artifact`)
and says what it is, so a client renders a card without parsing agent output:

| `kind` | When | Fields added |
|---|---|---|
| `branch` | `branch {repository, branch, commit}` that the gate accepts | `repository` (`host/owner/name`, lower case), `branch`, `sha` (full), `shortSha` (7) |
| `checks` | `checks {passed, commit, summary?, findings?, base_commit?}` that the gate accepts (a finding is a string or an object `{check?, message?, preexisting?, base_commit?}`, see [The agent's `checks` artifact](the-agent-s-checks-artifact.md#the-agents-checks-artifact)) | `passed`, `sha`, `shortSha`. The findings stay in `text` and in the `vymalo.check` card |
| `pull_request` | `pull_request` (a data part with `url`, `number?`, `repository?`, `branch?`) or "Pull request" (a url part), with an `https` URL of at most 2 KiB on one line, without a backslash, whose authority is a host without user information (no `@`) | `url`, `number?` and `repository?` **read from the URL** (the digits after `/pull/`, `/pulls/` or `/merge_requests/`, and the `host/owner/name` before it; both absent when the URL is not of that shape), never from the payload: a payload `repository` or `number` that disagrees with the URL is ignored, so a card cannot put a trusted label on a link that goes elsewhere. `branch?` is the payload's |
| `file` | A file an agent handed over that the artifact store **kept** ([ADR 0032](../../architecture/09-architecture-decisions.md): the event's `file`) | `href` (relative to the API's origin, the route the **viewer** reads the file by: `/api/threads/<thread>/artifacts/<sha256>` for the owner ([`getArtifact`](../chat-api.yaml)), and for a reader of a share link the link's own, `/api/shared/<token>/artifacts/<sha256>` signed in ([`getSharedArtifact`](../chat-api.yaml)) or `/api/public/shared/<token>/artifacts/<sha256>` for anybody ([`getPublicSharedArtifact`](../chat-api.yaml)), see [Reading a shared thread](reading-a-shared-thread.md#reading-a-shared-thread)), `sha256` (64 lower-case hex digits), `size` (bytes), `filename?` (the agent's name, cleaned; untrusted text), `preview`: `"image"` (png, jpeg, gif, webp, svg: the API serves it inline, an SVG sanitized), `"text"` (`text/plain`, `application/json`) or `null` (an attachment only). `mimeType` is the type the worker **sniffed** |
| `file` | Anything else, including a `branch` or `checks` artifact the gate cannot use, a pull request without a usable URL and a file that was **not** kept (no `href`: it is followed by an `error` that says why, [ADR 0032](../../architecture/09-architecture-decisions.md)) | nothing |

A client tells a kept file from the other `file`s by `href`. It fetches the file only from `href` (never from `uri`), draws
a `preview: "image"` as an `<img src>` and a `preview: "text"` as text, and offers every file as a download
(`?download=1`); it draws nothing for `preview: null`. The golden is [`file.events.json`](../examples/file.events.json)
(its frames: [`agui/file.agui.json`](../examples/agui/file.agui.json)).

`name`, `mimeType`, `uri` and `text` are kept as sent. The fields are derived from agent output:
a client shows `url` as a link only because the projection already checked it (`https`, no user
information, no backslash), and a card that names the repository and number of a pull request
shows the ones its own `url` says, with the host when it is not a well-known one (the web: off
github.com and gitlab.com), or the bare host when the URL names neither.

## Inbound: AG-UI → core input

**The prompt signature has two forms.** The `metadata["vymalo.promptSignature"]` row below describes the compact JWS. The same
member also takes the person's envelope as a `COSE_Sign1` ([ADR 0120](../../architecture/09-architecture-decisions.md)).
The value is base64url without padding and has no dot, which is how the two forms are told apart. Its bytes are the untagged
array `[protected, {}, p, signature]`. `protected` holds `{4: kid, 15: {6: iat, 7: nonce}}`, with `kid` and `nonce` of 8 bytes.
`p` is attached and has 32 bytes. The signature has 64 bytes. The encoding is deterministic CBOR. A value that is not that
profile is the same `403 prompt_signature_invalid` as a malformed JWS. The orchestrator checks the shape and nothing else, and
passes the string on unchanged.

**The header carries it first.** The run route reads the envelope from the `Prompt-User-Signature` header, and from the message's
`metadata["vymalo.promptSignature"]` as the compatibility path. If both are sent and differ, the answer is a 400
`prompt_signature_conflict`. A header that is sent twice, blank or not text is a `403 prompt_signature_invalid`. An attach, a
cancel and a surface action never read it.
