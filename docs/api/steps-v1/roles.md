# Steps: who does what


- **Agent:** reports a step as a `working` status update whose message metadata carries the step. A plain text label serves anyone ignoring the extension. It reports the start, an update now and then, and the end.
- **Orchestrator:** activates the extension only for an agent whose live card lists it. Turns each valid report into an `agent_step` event with the step's **path** (the chain of step ids it runs under). Keeps the log bounded ([coalescing](3-the-report.md#4-what-the-orchestrator-logs)). Projects the tree to AG-UI. It reports steps of its own (a relayed tool call, an agent it asked) the same way.
- **Screen:** one line per level, a spinner while it works, failures always visible.
