# Questions: how each explore mode runs

Part of [questions (v1)](../questions-v1.md).

| Mode | Who starts it | When | Access tier | The report goes to |
|---|---|---|---|---|
| `spike` | the person, with Preview | before choosing. The set stays open, and choosing never starts it. | `plan`, always | the person, in the helper's child thread |
| `implement` | the agent that asked | after the answer that chose the option is recorded. The client shows "If you choose this, …" and no button. | the tier of the answer's message ([`access-tier-v1.md`](../access-tier-v1.md)) | the agent that asked |
| `investigate` | the agent that asked, when the person presses Dig deeper | the answer is sent back with `investigate` ([section 6](6-the-answer.md)), and the set closes. | `plan`, always | the agent that asked, which may ask a new set |

- A **spike** is a person's `start` of [`child-sessions/v1`](../child-sessions-v1.md) with `keepOpen: false`, the option's `brief` as its text and tier `plan`. It counts against the helper's own limits. A refusal shows on the button. Pressing Preview again opens the same session.
- The agent MUST start an **implement** helper when the answer names its option. It starts it before its model reads the answer, and tells the model the session's id.
- An **investigate** helper reads and reports, and changes nothing. When its round ends, the agent reads the report and MAY ask a follow-up set.
- The client counts the previews and digs of a set, at most 3.
