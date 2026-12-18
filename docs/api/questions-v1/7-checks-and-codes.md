# Questions: 7. The checks and their codes

Part of [questions (v1)](../questions-v1.md).

The same checks run on the device, in the orchestrator before it writes anything, and in the agent. One Rust crate, `adam-questions` of adam-rs, holds them, the JSON Schema and the test vectors.

A `resume` that breaks a rule gets **422** and `{code, question?, detail}`, and nothing is written. The codes are closed:

| Code | When |
|---|---|
| `not_pending` | `askId` is not the set the thread waits on, or it was already answered |
| `too_large` | over 16 KiB as JSON |
| `unknown_question` | an entry names a question the set does not hold, or names one twice |
| `missing_required` | a required question has no entry |
| `cannot_skip` | a required question is skipped |
| `too_few` | fewer choices than `min`, or a `single` with neither a choice nor Other |
| `too_many` | more choices than `max`, or a `single` with two |
| `not_offered` | a choice that is not an option, or a member the kind does not take |
| `text_too_long` | Other or a `text` value over its limit |

More codes: [numbers, dates and files](checks-values-and-files.md).

`question` names the question when there is one. `detail` is a sentence for the person, such as "Above the most, 150 000".
