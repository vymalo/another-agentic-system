# A2A extension: thread tools (v1): A person's own servers

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## Attached servers and the relay (slice 8) (continued)

### A person's own servers

*Built 2026-10-15 ([ADR 0046](../../architecture/09-architecture-decisions.md), decisions
4 and 5, slice 5a).* With `userToolServers.enabled`, the relay also serves the servers a person added themselves
(`POST /api/user-tool-servers`, [`chat.cstack`](../../../orchestrator/schema/chat.cstack)). Everything above holds for them except what this section
changes. Each change is about trust: the URL is a stranger's, and the orchestrator calls it with the person's credential.

Next: [part 2](a-person-s-own-servers-2.md).
