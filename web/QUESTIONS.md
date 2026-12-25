# Questions in the chat

*Added 2026-12-07 ([ADR 0129](../docs/architecture/09-architecture-decisions.md), [`questions/v1`](../docs/api/questions-v1.md)).*
When an agent pauses with a question set, the chat shows a stepper above the message box (`components/questions/`). The
set is `metadata["vymalo.questions"]` of the interrupt. The page draws what the set says and knows no question of its own.

- **The kinds.** One question at a time, of any of the six kinds.
  - `single` and `multiple` are radio buttons or check boxes. **Other** is always offered. The recommended option is chosen
    and marked at first. A search field appears past 8 options.
    An option's `code` is drawn in its tile (`metadata["vymalo.questionsWithCode"]`, there only when an option has one).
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

Continued: [QUESTIONS-2](QUESTIONS-2.md).
