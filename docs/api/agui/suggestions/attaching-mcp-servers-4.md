# AG-UI binding: Suggestions (6 of 8)

[All parts](../suggestions.md)

`activityType: "vymalo.tools"` has `content: {attached?: [id], detached?: [id], at}`: one of the two members, the ids that came or
went (the schema is in [Activity contents](../actions/vymalo-schemas.md#activity-contents)). Goldens: `tools-attach.events.json` (a thread created with one
server, then a `PUT` that adds another and drops the first), `agui/tools-attach.agui.json` (what a live viewer reads for it).

### A relayed call is a step

A call of a relayed tool (`<server>__<tool>` on the thread's endpoint) is reported by the orchestrator as **one step**
([`steps-v1.md`](../../steps-v1/3-the-report.md#6-steps-the-orchestrator-reports-itself)), so it is the same two `agent_step` events and the same
`vymalo.step` activities as any tool step ([Nested steps](../the-agent-s-checks-artifact/the-verifier-as-a-subagent-5.md#nested-steps)), with what makes it recognisable:
