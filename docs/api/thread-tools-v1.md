# A2A extension: thread tools (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/thread-tools/v1`
- **Status:** ✅ built · ([status and decisions](thread-tools-v1/status.md)).

## Purpose

Give an agent **one MCP endpoint** per thread. Through it the agent reaches what the orchestrator holds for it: the UI catalog, the person's attached tools and the agents it may ask. The agent needs no other credential, and no tool server's credential travels in an A2A message or reaches the log or outbox ([ADR 0024](../architecture/09-architecture-decisions.md)). The orchestrator sees each call, so it can report a step ([ADR 0025](../architecture/09-architecture-decisions.md)).

An agent whose card does not list it gets nothing.

## More

- [Status](thread-tools-v1/status.md), [the card and the token](thread-tools-v1/card.md)
- [The message](thread-tools-v1/the-message.md#the-message), [the token and endpoint](thread-tools-v1/trying-it.md), [the tools](thread-tools-v1/the-tools.md#the-tools)
- [secret_collect](thread-tools-v1/secret-collect.md), [`ask_agent`](thread-tools-v1/ask-agent.md#ask_agent), [the child task](thread-tools-v1/the-child-task.md)
- [Attached servers and the relay](thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8), [a person's own servers](thread-tools-v1/a-person-s-own-servers.md), [as built](thread-tools-v1/as-built.md)
- Verification: [2026-10-01](thread-tools-v1/the-child-task.md#verified-and-unverified-2026-10-01), [2026-10-02](thread-tools-v1/verified-and-unverified-2026-10-02.md)
