# AG-UI binding: Asked agents as subagents (12 of 12)

[All parts](../asked-agents-as-subagents.md)

The child's own stream is an ordinary one, with one difference: its `job_started` names the round it follows (`vymalo.job` with
`round: {number, by?}`, job 1 for the first round, which no message started). The goldens are hand-written logs, in
`docs/api/examples/` with the others (no real agent can produce a session yet), and part of every suite that runs on the goldens:
[`sessions`](../../examples/agui/sessions.agui.json) (two sessions under a sub-agent step: a blocked round that ends done, a kept-open
session with rounds done and canceled, a close, a report after the agent finished and a late close),
[`sessions-failed`](../../examples/agui/sessions-failed.agui.json) (a failed round, `session_failed`) and
[`sessions-child`](../../examples/agui/sessions-child.agui.json) (the child's log, two rounds), and for a person's side
[`sessions-person`](../../examples/agui/sessions-person.agui.json) (a start asked, opened by the person, reported, closed),
[`sessions-person-child`](../../examples/agui/sessions-person-child.agui.json) (the prompt, a second round, a steer, a close asked, the state `closed`)
and [`sessions-start-failed`](../../examples/agui/sessions-start-failed.agui.json) (a start the agent refused, in its words). The reference client reads them in CI.
