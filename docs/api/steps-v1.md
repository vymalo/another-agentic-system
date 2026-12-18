# A2A extension: steps (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/steps/v1`
- **Status:** ✅ built · on the orchestrator's side. **Revised, additive:** a step may carry `input` and `output` ([ADR 0030](../architecture/09-architecture-decisions.md)).
- **Decided in:** [ADR 0025](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that delegate or call tools (adam-coder and its OpenCode bridge first), and by the orchestrator for steps it reports itself.

## Purpose

An agent's work has a shape: the thread's agent, a sub-agent it handed a task to (OpenCode, over ACP), and their tools and commands.

This extension lets an agent say **which step** each progress report is about and **under which step it runs**. The orchestrator keeps a tree and a small log, and the screen shows a line per level that opens on demand. An agent that does not list it is one level: its status text shows under it.

## More

- [Who does what](steps-v1/roles.md)
- [The card and activation](steps-v1/card.md)
- [The lifecycle of a step](steps-v1/lifecycle.md)
- [The files a run changed, the sources of an answer, `canWrite`](steps-v1/artifacts.md)
- [The report, what is logged, AG-UI, the orchestrator's own steps, verification](steps-v1/3-the-report.md)
