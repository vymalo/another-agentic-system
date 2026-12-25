# Questions in the chat, continued

Part of [Questions in the chat](QUESTIONS.md).

- **The checks run twice.** The page holds Next on an answer that breaks a rule and says why in words
  (`lib/questions/draft.ts`, with the orchestrator's rules and codes). The orchestrator checks again before it writes
  anything.
- **A refusal.** A 422 `{code, question, detail}` goes on the question it names. The stepper moves there, shows the
  `detail` and keeps every answer. The set is open again, so the person fixes it and sends again.
- **The answer** is a run that `resume`s the interrupt with `{askId, answers}`, one entry a question. The message the
  person sees in the thread is the answers in words.
- **The message box.** For a set of the agent's own, the box is off: words cannot answer questions by name. A wait with no set
  arrives as one required `text` question. The stepper draws it, and the box answers it too, as it always did.
- **Files.** A `file` question lists the files the thread already keeps, narrowed to the types it allows. The page has no
  upload yet.
- **Not built.** The helper on an option (`explore`, **Dig deeper**), which the orchestrator drops for now. The person's note
  on an answer.

The mock's `questions` script asks a set with one question of every kind (`OFFSITE_SET` in `mock/scripts.ts`), and
`questions-code` one question whose options have a `code` (`FIX_SET`).
`POST /__mock/refuse-next-answer?thread=&code=&question=&detail=` makes the next answer a 422. `e2e/questions.spec.ts` uses
both.
