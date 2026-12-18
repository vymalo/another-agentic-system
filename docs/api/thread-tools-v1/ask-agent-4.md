# A2A extension: thread tools (v1): ask_agent: Input

Part 4 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

### Input

```json
{"name": "ask_agent",
 "title": "Ask a mentioned agent",
 "description": "Ask one of the agents the person mentioned to do part of the work and wait for its answer. The agent does not see this conversation: put everything it needs in message. Asking the same agent again continues its conversation, and answers its question if it asked one in words. If the result has form: true, the agent showed the person a form: only the person can answer it, so tell them, and do not ask that agent again (the call is refused).",
 "inputSchema": {"type": "object", "additionalProperties": false, "required": ["agent", "message"], "properties": {
   "agent": {"type": "string", "description": "the agentId of a mention"},
   "message": {"type": "string", "minLength": 1, "maxLength": 16000},
   "timeout_secs": {"type": "integer", "minimum": 10, "maximum": 7200,
                    "description": "Lowers the ask's timeout; it never raises the deployment's"}}},
 "_meta": {"thread-tools/v1": {"reportsStep": true, "timeoutSecs": 1830}}}
```

Next: [part 5](ask-agent-5.md).
