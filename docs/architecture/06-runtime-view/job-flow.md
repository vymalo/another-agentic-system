# How a job flows

Target design, MVP steps 3 to 7. Steps 1 and 2 exist. Back to [Runtime view](../06-runtime-view.md).

![You start a job in the web, which calls runAgent through the edge. The orchestrator writes the thread and an outbox row in one transaction, plans with an agent and fans out subtasks. It runs checks, sends findings back for rework and asks for review. It appends every step to the log and streams AG-UI frames to the web.](job-flow.svg)

- Planning, workers and reviewers are A2A agents; the verifier is CI by webhook or a verifier agent.
- Each subtask runs in parallel on its own branch.
- Every step is appended to the event log, and every replica is notified, so the chat renders live.
