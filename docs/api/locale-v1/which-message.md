# Locale: which message carries which tag

Part of [the locale extension (v1)](../locale-v1.md).

| The message is | Its locale |
|---|---|
| the person's message in the web: first, follow-up, Stop & send (the held text included) | the tag the run named |
| a steer into a running task, and the delegation a refused steer becomes | the tag the run named |
| a fork's first message (`locale` of `POST /api/threads/{id}/fork`, or the run's `vymalo.locale`) | the tag the request names, as its `tier` is |
| an edit (`replace`) that names none | the tag of the message it replaces |
| a redelivery of a message that never reached the agent | the tag its `user_message` recorded |
| a message from the MCP surface, and a person's start of a child session | none: neither request has a member for one |
| the orchestrator's own: a gate rework, a verifier's task, an `ask_agent` child task | none |
| an A2UI action | none: it is a gesture on a surface, not a message of a screen |

The language of a screen is not the core's, and a child task is the agent's own business.
