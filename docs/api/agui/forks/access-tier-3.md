# AG-UI binding: Forks (13 of 13)

[All parts](../forks.md)

- **To the agent:** only when the live card read at the send still honours the tier; any other agent is sent the message it always
  was. What the orchestrator sends on the thread's behalf (the gate's rework, the delegation of an A2UI action, an answer to a
  blocked job) goes under the tier of the person's last message of the job, so the web sends nothing for them; an answer or an
  action given without a tier continues the last choice, capped by the person's role and rounded down to what the card honours
  ([`access-tier-v1.md`](../../access-tier-v1/5-the-agent-s-duties.md#6-the-orchestrators-own-messages-and-sub-agents)).

```
POST /agui/agents/coder   forwardedProps: {"vymalo.tier": "plan"}
                          messages: [{role: "user", content: "look at the build"}]
TEXT_MESSAGE_START {messageId, role: "user", metadata: {"vymalo.actor": {...}, "vymalo.tier": "plan"}}
```
