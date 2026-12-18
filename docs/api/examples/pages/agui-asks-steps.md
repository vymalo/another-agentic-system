# AG-UI streams: asked agents and nested steps

Part of [AG-UI streams](ag-ui-streams.md).

- **`ask-agent`** ([`agui.md`](../../agui/asked-agents-as-subagents/asked-agents-as-subagents.md#asked-agents-as-subagents), ADR 0026): each ask is a subagent named after the asked agent (`sub-ask-<n>`).
  - It nests by `parentSubagentRunId` under the asker's, with a `vymalo.ask` activity (`ask-<n>`, said again with `replace` at its end).
  - `sub-ask-1` and `sub-ask-3` start in the agent's invocation (`sub-2`). `sub-ask-2`, which `coder` asked, starts in `sub-ask-1` and ends first.
  - A completed ask ends with `SUBAGENT_FINISHED` `result: {state: "completed"}`. The failed one (`sub-ask-3`) ends with `SUBAGENT_ERROR` `ask_failed`.
- **`steps` and `steps-ask`** ([`agui.md`](../../agui/the-agent-s-checks-artifact/the-verifier-as-a-subagent-5.md#nested-steps), ADR 0025):
  - A sub-agent step is a subagent (`sub-step-<seq>`, started in the agent's invocation). Every step is a `vymalo.step` activity (`step-<seq>`, `replace: true` at each event).
  - A command is attributed to the sub-agent running it. A failed command is an activity and no more.
  - In `steps-ask` the step is open when the agent asks. Its subagent suspends with the invocation. In the resuming run the end of the command and sub-agent only say their activities again.
