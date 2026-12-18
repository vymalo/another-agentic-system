# Steps: who does what


- **Agent:** reports a step as a `working` status update whose message metadata carries the step (plus a plain text label for anyone ignoring the extension): its start, an update now and then, and its end.
- **Orchestrator:** activates the extension only for an agent whose live card lists it. Turns each valid report into an `agent_step` event with the step's **path** (the chain of step ids it runs under), keeps the log bounded ([coalescing](3-the-report.md#4-what-the-orchestrator-logs)), and projects the tree to AG-UI. It reports steps of its own (a relayed tool call, an agent it asked) the same way.
- **Screen:** one line per level, a spinner while it works, failures always visible.
