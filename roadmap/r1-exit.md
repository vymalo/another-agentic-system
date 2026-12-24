# R1 exit criteria

Part of the [roadmap](../ROADMAP.md), after [R1](r1.md). Measured on a real deployment with a real model:

1. For 7 days, the owner and at least 3 people outside the maintainers chat on it.
2. No model call is made without a person's credential, in the endpoint's own record, and no agent holds a model key.
3. The person's usage record and the endpoint's record agree, call for call, 7 days running.
4. A person over their limit sees the pause, and the run continues once the limit is lifted.
5. `cargo xtask dev e2e rbac` passes against the deployment, and the restore drill has passed.
6. The human tests sys#202 and sys#205 pass on it.
7. The orchestrator adds at most 1 s at p95 between a message accepted and the agent's first model request.
8. Agent-team's end-to-end is green, and one live hand-off between two agents, approved by a person, is recorded.
9. The owner tries the chat and accepts it (ADR 0037).
10. A2UI v1.0 is the only dialect: sys#380's proofs are green, and nothing writes or relays v0.9.1.
11. Push works: `cargo xtask dev e2e notify` is green and a real device receives one push with no word of the thread.
