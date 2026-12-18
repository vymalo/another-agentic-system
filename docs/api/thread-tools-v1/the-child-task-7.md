# A2A extension: thread tools (v1): The child task, part 7

Part 7 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

*Decided 2026-10-17 on the owner's choices "end the ask" and "send asks the catalog"; the alternative, showing the form to the person. Is not built ([ADR 0026](../../architecture/09-architecture-decisions.md)).* The orchestrator does not read the words of a message for an agent's convention of what a form answer looks like. That an agent takes no such answer from a text part is that agent's duty. Otherwise it is a new task in the same context with `referenceTaskIds` naming the earlier ask tasks to that agent in this job ([ADR 0021](../../architecture/09-architecture-decisions.md)).
- **The gate never sees an asked agent.** Its `branch`, `checks` and pushed commits do not reach the job's gate ([ADR 0018](../../architecture/09-architecture-decisions.md)). The addressed agent's work is what is verified. An asked agent's surface is read and dropped, never applied or drawn (the person does not see it). That it drew one is what ends the ask as a form when its task then waits.

Next: [part 8](the-child-task-8.md).
