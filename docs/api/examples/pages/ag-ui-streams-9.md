# Golden event transcripts: AG-UI streams, part 9

Part 9 of [Golden event transcripts: AG-UI streams](ag-ui-streams.md).

The `steps.agui.json` and `steps-ask.agui.json` goldens are the nested steps a viewer reads
([`../agui.md`](../../agui/the-agent-s-checks-artifact.md#nested-steps), ADR 0025): a sub-agent step is a **subagent** of the run
(`sub-step-<seq>`, started in the agent's invocation) and every step is a `vymalo.step` activity
(`step-<seq>`, said again with `replace: true` at each event of the step), a command is attributed to the sub-agent that
runs it, and a failed command is an activity and no more (the run goes on). In `steps-ask` the step is open when the agent asks:
its subagent suspends with the invocation (`suspended`, no interrupt ids of its own), and in the run that resumes the end of
the command and of the sub-agent only say their activities again, attributed to the invocation. The reference client's
`expected/steps.json` shows the tree it holds: both steps `completed` (or `failed`), with their paths and their `startedAt`.

Next: [part 10](ag-ui-streams-10.md).
