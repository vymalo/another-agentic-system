---
sidebarTitle: "6 · Runtime view"
---

# Runtime view

How work moves at run time. The built system delegates a whole thread to one agent; the multi-agent flow is the target design.

- [How a job flows](06-runtime-view/job-flow.md): the target sequence, from message to pull request.
- [Job lifecycle](06-runtime-view/job-lifecycle.md): the target states, and the rule for finished jobs.
- [Verifying and rework](06-runtime-view/verifying.md): the built gate, its states and attempts.
- [The gate](06-runtime-view/the-gate.md): which sources it requires, and what the chat shows.

The built states are `queued`, `working`, `blocked`, `done`, `failed` and `cancelled`; planning, verifying and reviewing arrive with MVP steps 3 to 5.
