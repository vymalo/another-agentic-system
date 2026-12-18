# Thread tools: security notes

Part of [thread tools (v1)](../thread-tools-v1.md).

- A token is a capability for one thread until it expires: whoever holds it can call that thread's tools. With the relay and `ask_agent` that is more than reading a catalog. A relayed call uses the server's credentials, and an ask runs another agent. So the token is scoped to one thread and one caller, and it never leaves the A2A message, the agent and its calls.
- The key is deployment configuration, like the webhook secrets: anyone with it mints a token for any thread. Keep it out of images, logs and `Debug` output; rotate it ([the token](token.md)).
- What a tool returns goes into an agent's model: a relayed result or an asked agent's answer is untrusted text (prompt injection). The orchestrator does not interpret it.
- **The relay is an outbound surface.** Servers come only from the deployment's configuration, never from a person or agent; a response is cut at 256 KiB. No credential is logged or stored (tests search every table, the event log, the export and the frames for the bearer).
- **An ask runs another agent** for the person. So each ask is checked against what the person may invoke (`agent.invoke`) when it is made, not only when mentioned. An asked agent never reaches the gate.
- The endpoint has no browser use, so it needs no cookie or CORS and must not be routed from the public edge.
