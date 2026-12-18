# AG-UI binding: Suggestions (8 of 8)

[All parts](../suggestions.md)

```
SUBAGENT_STARTED …                                                      # the agent that made the call
ACTIVITY_SNAPSHOT {messageId: "evt-4", activityType: "vymalo.step", content: {id: "tool-<call id>", kind: "tool", label: "Web search · echo", state: "running", icon: "mcp-server:websearch", input: {…}, path: [], at, startedAt}}
ACTIVITY_SNAPSHOT {messageId: "evt-5", activityType: "vymalo.step", content: {…, state: "completed", output: {text: "…"}}}
```

An agent does not report a step of its own for such a call (the tool says `reportsStep: true`), so the screen draws it once.
Goldens: `tools-relay.events.json` (a thread created with a server attached, the agent's call of its tool, one step
`running` → `completed`), `agui/tools-relay.agui.json` (what a live viewer reads for it).
