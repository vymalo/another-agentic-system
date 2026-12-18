# Agent mode: the hold rule

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## The hold rule

A mode holds until another is picked, as the tier does. The **newest message that names one wins** from the agent's next step; a message that names none leaves it (adam's behaviour, *verified 2026-11-27*). The ladder above applies when a **new task** starts. Within a task an unpicked message keeps the mode, and clearing the thread default cannot return a running task to the agent's default. *Unverified:* that a new task never inherits the last one's mode. adam's docs cover only holding within a task. The orchestrator never carries a mode from one job to the next.

The job's last mode is carried on, as the tier is, by:

- the gate's reworks (a failed check, a CI report, a verifier's findings, a timer ending a wait);
- the delegation of an A2UI action;
- an answer to a blocked job;
- an MCP `answer` or post to an unfinished job.

An MCP `start_job` resolves the mode as a first message: the message's, then the thread's, then none. So does an MCP message to a finished job, which starts a new job. Nothing goes to a child's task. A child starts in its parent's mode, which is adam's doing.
