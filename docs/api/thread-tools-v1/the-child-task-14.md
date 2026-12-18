# A2A extension: thread tools (v1): The child task, part 14

Part 14 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

- **The relay is an outbound surface.** The servers come only from the deployment's configuration, never from a person or
  an agent; a response is cut at 256 KiB; a credential is never logged or stored (the relay's tests search every table of the database, the event log, the export and
  the frames for the bearer); a server's result and an asked agent's answer are untrusted text in the agent's model.
- **An ask runs another agent** on the person's behalf, so each ask is checked against what the person may invoke
  (`agent.invoke`) when it is made, not only when the agent was mentioned, and an asked agent never reaches the gate.
- The endpoint has no browser use, so it needs no cookie and no CORS; it must not be routed from the public edge.

## Verified and unverified (2026-10-01)

*Verified 2026-10-01:*

Next: [part 15](the-child-task-15.md).
