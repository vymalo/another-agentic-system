# Choices: versions 2 and 5

`Choices` asks up to 8 questions at once, each with 2 to 8 options at first (radio buttons, or checkboxes when `multiple`). One submit sends **one** action; the answer is in [the answer](../answers/answer.md). The schema is written once, in [the Choices schema](../answers/schema.md), which only adds to every earlier version: a Choices of version 2 to 7 is valid and reads and answers as before.

**Version 5** adds members only. An agent sends them only when the thread's catalog is **version 5 or more** (the `ui-catalog/v1` metadata or `get_ui_catalog`); on an older screen it sends the subset it has, or asks in words.

| Level | Member | Meaning |
|---|---|---|
| Form | `title` | heading (at most 120) |
| | `description` | why the agent asks, plain text, no Markdown (at most 500) |
| | `freeInput` `{label?, placeholder?}` | an "anything else" box (at most 2,000), sent as the answer's `note`; `label` defaults to "Anything else you want to add?" |
| | `submitLabel` | the button's words |
