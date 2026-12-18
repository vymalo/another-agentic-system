# Run input: answers

| Input | Core effect |
|---|---|
| `resume:[{interruptId:"int-n", status:"resolved", payload:{askId, answers}}]` on a blocked thread | The answer to the interrupt's question set, checked before anything is written. A refusal is 422 `{code, question?, detail}` and the set stays open ([checks](../../questions-v1/7-checks-and-codes.md)). A good answer is `questions_answered` plus a `user_message` carrying the answer part and its files; the A2A task continues. `{askId, skipped: true}` is Not now. With no set, the one `text` question's `value` goes to the agent as text. `{text}` alone is 422 |
| `resume` `cancelled` plus a new user message | `Input::UserMessage` with the new text |
| `resume` `cancelled`, nothing new | `Input::Cancel` |
| `resume` on a thread that is not blocked, or naming an unknown id | Entries ignored with a warning |

