# Commands: what this does not do

Part of [commands (v1)](../commands-v1.md).

- **No core event and no message field.** A command is the message's text. Nothing is added to `user_message`, and an export shows `/name <arguments>`.
- **No per-message choice and no setting.** No chip, thread setting or default command.
- **No new route and no server-side list.** The offer is the agent's card. The orchestrator has no command of its own.
- **No menu of the person's prompts here.** The [prompt library](../prompts-v1.md) is the person's. A `/` menu that mixes both is a later slice (P3 of [ADR 0067](../../architecture/09-architecture-decisions.md)).
- **No remote commands in the client half.** An agent may serve one through an MCP server. A client sees it as any other command.
