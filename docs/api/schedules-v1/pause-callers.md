# Schedules: who pauses

Part of [pause and resume](pause.md).

**Who calls it.** Only the orchestrator, for the kill switch: it pauses a person's agent-kept schedules when an operator blocks them and resumes them when the block lifts. Each worker pass reads the agent's `list` and calls only where agent and switch disagree, so a failed call is repeated. A person has no route for it, and a card that does not declare `pause` is never sent the operation.

**Without the declaration** the agent is not paused and still runs. The orchestrator records none of its firings in the person's thread while the person is blocked.
