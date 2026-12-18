# Commands: 5. The orchestrator

Part of [commands (v1)](../commands-v1.md).

The orchestrator's whole part is the card read and the capabilities document. It:

- reads the card on every `GET /agui/agents/{agentId}/capabilities`, never caches it, and matches the URI exactly (ADR 0008);
- puts `custom["https://agents.vymalo.com/a2a/extensions/commands/v1"] = {commands: [{name, description, argumentHint?}]}` in the document while the card lists the extension with well-formed params, and no key when it lists none or lists it badly;
- never sends a command: no `A2A-Extensions` header for this URI, no metadata member, no expansion. The person's message (`/review acme/widgets`) is logged and sent as written, so the log and an export show the invocation, not the agent's expansion;
- decides nothing about a command. It is not a permission, a tier or a tool. A command the agent's tools cannot carry out fails inside the task.

The offer is per agent and read live, so a redeployed agent shows its new list on the next request. Nothing of the list is stored in a thread.

[What this does not do](what-this-does-not-do.md).
