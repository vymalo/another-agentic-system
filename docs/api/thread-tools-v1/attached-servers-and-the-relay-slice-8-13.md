# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 13

Part 13 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

This is what makes the existing rule of [`steps-v1.md`](../steps-v1/3-the-report.md) enforceable: an agent that sees
`reportsStep: true` knows the orchestrator reports the call, and one that sees nothing knows it does not. The orchestrator
does not merge or drop a step an agent reports (steps are data from the agent, steps-v1 section 3): an agent that reports
one anyway has two lines on screen.

Next: [Errors of a call](attached-servers-and-the-relay-slice-8-14.md).
