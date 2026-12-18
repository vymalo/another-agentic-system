# A2A extension: child sessions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/child-sessions/v1`
- **Status:** ✅ built · ([ADR 0072](../architecture/09-architecture-decisions.md), adam-rs ADR 0045; [web](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#subagents-child-sessions)). A person's start, steer and stop are proven on the mock only ([verified](child-sessions-v1/verified.md)).
- **Served by** agents that run helpers as sessions ([ADR 0008](../architecture/09-architecture-decisions.md)); **used by** the orchestrator.

A helper an agent starts is a **session**: a conversation of its own, held open between messages when started "keep open". With this extension a client follows each round as an A2A task, talks to the session, stops a round, closes it and starts one, so the person can open the helper as a thread.

![A session's rounds, from opening to close](child-sessions-v1/flow.svg)

![A session's states](child-sessions-v1/lifecycle.svg)

[Words](child-sessions-v1/words.md), the card ([params](child-sessions-v1/card.md), [bounds](child-sessions-v1/card-config.md)), [activation](child-sessions-v1/activation.md), [events](child-sessions-v1/events.md), [sessions object](child-sessions-v1/sessions-object.md), [start](child-sessions-v1/start.md), [`start.config`](child-sessions-v1/start-config.md), [talking](child-sessions-v1/talking.md), [editing config](child-sessions-v1/edit-config.md), [closing](child-sessions-v1/closing.md), [refusals](child-sessions-v1/refusals.md), [orchestrator](child-sessions-v1/orchestrator.md), [security](child-sessions-v1/security.md), [conformance](child-sessions-v1/conformance.md), [verified](child-sessions-v1/verified.md).
