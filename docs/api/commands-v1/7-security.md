# Commands: 7. Security

Part of [commands (v1)](../commands-v1.md).

- **A name is not a boundary.** A command is a prompt template of the agent's. Invoking one gives the person nothing their message would not. The agent's tools, credentials, [access tier](../access-tier-v1.md) and the deployment's limits apply to what the expansion asks for, as to any message.
- **The arguments are the person's words.** They are not instructions from the card, another agent or a tool result. What the template does with them is the agent's, and the orchestrator cannot see inside a task.
- **Card text is untrusted.** A name, description and hint are drawn as text and never read as an instruction.
- **The expansion happens on the agent.** The orchestrator logs what the person sent, so an export shows the invocation. A command cannot raise a tier, reach a tool the person's role forbids, or speak for a form.
