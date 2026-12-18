# Golden event transcripts: AG-UI streams, part 4

Part 4 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `verify-verifier-green.agui.json` and `verify-verifier-red.agui.json` goldens are the same story with a **verifier agent**
([`../agui.md`](../../agui/the-agent-s-checks-artifact.md#the-verifier-as-a-subagent)): the verifier is a subagent of its own (`sub-verify-<verification>`,
named after the agent), started by the `pending` card of the `verifier` source and ended by its verdict
(`SUBAGENT_FINISHED` with `result: {"passed": …}`), so the green one has four subagents (the worker, the verifier, the worker,
the verifier). Their event logs are produced with the fake agent's `verify-reviewed` script (a worker that pushes and says what it
did) and the fake verifier's scripts `FindingsThenPass` and `AlwaysFail`.

Next: [part 5](ag-ui-streams-5.md).
