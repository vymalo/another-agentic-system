# AG-UI binding: Inbound: AG-UI → core input (continued) (2 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

| `RunAgentInput` / request | Core effect |
|---|---|
| Messages whose ids are already in the log, with the same words | Ignored: reconciliation by id, so a client that re-sends the whole transcript works (the web sends only the one new message, or only the `resume`) |
| A message whose id the log holds, sent with **other** words | 422 `message_id_reused`, before the stream and before anything is written: an id is bound to the text it was first written with (ADR 0082, C4), so an edited draft needs a new id. It is neither dropped silently nor attached to the run of the message it claims to be |
| `resume:[{interruptId:"int-n", status:"resolved", payload:{askId, answers}}]` on a blocked thread | The answer to the interrupt's question set, checked before anything is written: a refusal is 422 `{code, question?, detail}` and the set stays open ([checks](../../questions-v1/2-answers-and-helpers.md#7-the-checks-and-their-codes)). A good answer is `questions_answered` plus a `user_message` carrying the answer part and its files; the A2A task continues. `{askId, skipped: true}` is Not now. With no set, the one `text` question's `value` goes to the agent as text. `{text}` alone is refused (422) |
| `resume` `cancelled` plus a new user message | `Input::UserMessage` with the new text |
