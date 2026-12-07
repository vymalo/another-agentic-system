# Questions in the chat

*Added 2026-12-07 ([ADR 0129](../docs/architecture/09-architecture-decisions.md), [`questions/v1`](../docs/api/questions-v1.md)).*
When an agent pauses with a question set, the chat shows a stepper above the message box (`components/questions/`). The
set is `metadata["vymalo.questions"]` of the interrupt. The page draws what the set says and knows no question of its own.

- **The kinds.** One question at a time, of any of the six kinds.
  - `single` and `multiple` are radio buttons or check boxes. **Other** is always offered. The recommended option is chosen
    and marked at first. A search field appears past 8 options.
  - `text` is a line, or a box when the question says `multiline`.
  - `number` is typed as text, so `12.5` stays exact, and shows its unit.
  - `date` and `file` follow the set.
- **A set this build cannot read.** A set that breaks a rule of the contract is not read. Neither is a set with a kind this
  build lacks. The box then answers, as it does for any wait.
- **Where you are.** A progress bar with its words ("Question 2 of 6"). **Back**. **Skip**, only on a question that is not
  required. **Next**. The next question takes the focus, so a screen reader says it.
- **The review.** The last step lists every answer, with **Change** beside each, and **Submit answers**. A set of one
  question has no progress and no review. Its button is **Submit answer**.
- **Not now** is on every step. It sends `{askId, skipped: true}`. The run goes on without the answers.
- **The checks run twice.** The page holds Next on an answer that breaks a rule and says why in words
  (`lib/questions/draft.ts`, with the orchestrator's rules and codes). The orchestrator checks again before it writes
  anything.
- **A refusal.** A 422 `{code, question, detail}` goes on the question it names. The stepper moves there, shows the
  `detail` and keeps every answer. The set is open again, so the person fixes it and sends again.
- **The answer** is a run that `resume`s the interrupt with `{askId, answers}`, one entry a question. The message the
  person sees in the thread is the answers in words.
- **The message box.** For a set of the agent's own, the box is off: words cannot answer questions by name. A wait with no set
  arrives as one required `text` question. The stepper draws it, and the box answers it too, as it always did.
- **A surface that asks.** When the agent asks on a surface of its own (a `Choices` or a button with an action), that surface
  is the question. The stepper does not draw the stand-in `text` question, which would cover the surface. The box still
  answers in words (`surfaceAsks` in `lib/a2ui/surfaces.ts`).
- **Files.** A `file` question lists the files the thread already keeps, narrowed to the types it allows. The page has no
  upload yet.
- **Not built.** The helper on an option (`explore`, **Dig deeper**), which the orchestrator drops for now. The person's note
  on an answer.

The mock's `questions` script asks a set with one question of every kind (`OFFSITE_SET` in `mock/scripts.ts`).
`POST /__mock/refuse-next-answer?thread=&code=&question=&detail=` makes the next answer a 422. `e2e/questions.spec.ts` uses
both.
