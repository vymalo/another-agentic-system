# Approvals: the ask

Part of [A2A extension: approvals (v1)](../approvals-v1.md).

## 3. The ask

It comes beside the unchanged status `input_required`, whose text is the question; an old client sees only the status. The orchestrator logs it as the event `tool_approval_asked`:

```json
{"callId": "call-7f3a", "tool": "write_file", "question": "Write notes.md?",
 "arguments": {"path": "notes.md"}, "argumentsCut": false}
```

| Member | Bound | Meaning |
|---|---|---|
| `callId` | 1 to 128 characters, one line | The call the agent waits on. The answer names it. |
| `tool` | 1 to 128 characters, one line | The tool's name. |
| `question` | at most 4096 bytes | What the agent asks, in words. |
| `arguments` | an object, at most 16 KiB of JSON | What the call runs with. Absent when none. |
| `argumentsCut` | boolean | The arguments were cut: they are not what runs. |
| `run` | string, optional | The run the call belongs to. |
| `expiresAt` | RFC 3339 time, optional | When the agent refuses the call by itself. Absent when it waits as long as it takes. |

A value over a bound refuses the whole ask: nothing is logged. Nothing is cut to fit: a cut value would show something other than what runs.

`argumentsCut` is `true` when the engine cut a string (512 characters ending in `…`) or replaced the input by its size. It is also `true` when no arguments are shown: the engine sends none for a call with none, so that call reads as cut. The orchestrator also sets it when it drops arguments (`ORCH_STEPS_RECORD_IO=false`). A client disables Allow, or warns, when it is `true`.

Over A2A the ask is a data part of media type `application/vnd.vymalo.approval+json`, beside the text part, in the message of the `input-required` status. A status with two such parts has no ask: which call its words are about is unknown.

Draw every text of the ask as text, never markup. Its key is `a2a:<run>:approval:<callId>`: a resubscribe logs nothing new.
