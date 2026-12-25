# A2A extensions: questions and approvals

Part of [the extension index](extensions.md#the-table).

| Extension | URI suffix | Status | What it is for | Contract |
|---|---|---|---|---|
| **Questions** | `questions/v1` | ⚠️ partial · the orchestrator's A2A side is built: it reads the set, records `questions_asked` and `_answered`, projects the interrupt, checks the answer. Embedded adapter, web and apps are not | A step-by-step set of up to 8 questions of six kinds, with proposed answers, attachments and skip. | [`questions-v1.md`](questions-v1.md), ADR 0129 |
| **Approvals** | `approvals/v1` | ⚠️ partial · experimental. Built for the embedded engine and for A2A (there off until `approvals.enabled`): the ask, its log, the answer and its guards. The run API and the web card are not | A tool call the agent holds for the person's yes, as data (tool, question, arguments), answered allow or refuse by the call's id. | [`approvals-v1.md`](approvals-v1.md), ADR 0135 |
