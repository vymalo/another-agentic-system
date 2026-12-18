# Network tier: 6. Sub-agents get nothing

Part of [the network tier extension (v1)](../network-tier-v1.md).

The orchestrator sends a tier only on the person's message to the thread's agent. It sends none on:

- an [`ask_agent`](../thread-tools-v1/ask-agent.md) child task or a verifier's task;
- any other task it starts for an agent;
- a message from the MCP surface, a webhook or a timer.

An asked agent works under its own deployment's network and its own default. A restriction that flows down a delegation needs every agent on the way to understand it. It would also tie the orchestrator to one vendor's idea of it. The access tier has the same rule.
