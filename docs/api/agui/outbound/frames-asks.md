# Frames: questions and approvals

| Log event | Context | Frames |
|---|---|---|
| `questions_asked{askId, set}`, `questions_answered{askId, outcome, answers}` | an agent paused with a question set, and the person answered it | **No frame** and no resume point of their own: the set rides the interrupt of the `RUN_FINISHED` the status makes, and the answer is the `user_message` that carries it. The owner's alone: a reader of a shared thread sees neither |
| `tool_approval_asked{callId, tool, question, arguments?, argumentsCut}` | an agent holds a tool call for the person's yes, through the adapter's read | `CUSTOM{name:"vymalo.approval", value:{the event's data, at}}`, in the run the ask belongs to (none open: a late-event run). The turn's pause ends as the interrupt it always did. The owner's alone |
| `tool_approval_answered{callId, decision, by}` | the decision on a held call. Nothing logs it yet | **No frame** yet, and no resume point of its own. The owner's alone |
| `trusted_request{component, hints}` | an agent asked the client to draw a trusted component, (a request for a component the card did not offer never reaches the log) | `ACTIVITY_SNAPSHOT{messageId:"trusted-<seq>", activityType:"vymalo.trustedRequest", replace:false, content:{component, hints:{name?, scopes?, expiresInDays?}, at}, metadata:{"vymalo.actor"}}`, no `subagentRunId`. No state change, no text: the client draws the interface from the card and the agent never sees a secret. With no run open: a late-event run ([`trusted-components-v1.md`](../../trusted-components-v1.md)) |
