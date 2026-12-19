# Asked agents as subagents

The thread's agent may ask an agent the person mentioned to do part of the work, with the thread tool [`ask_agent`](../../thread-tools-v1/ask-agent.md). The asked agent is a **subagent** of the one that asked, named after it, while the ask runs. A `vymalo.ask` activity says what was asked and how it ended.

![An ask: the subagent, its steps and its end](asks.svg)

- **Id and name.** The subagent is `sub-ask-<n>` (the ask's number in the job, from 1) and its name is the asked agent's id. The activity is `ask-<n>` (`ask_started.stepId`), `replace: true` at the end.
- **Outcomes** (figure): `completed`, `input_required`, `auth_required` end the subagent with `SUBAGENT_FINISHED{result:{state}}`. `canceled` (the person stopped the job, or the asking task ended) ends with `result state canceled`. `failed` or `rejected` ends with `SUBAGENT_ERROR ask_failed`. A passed deadline ends with `SUBAGENT_ERROR ask_timed_out`. If the asker's invocation suspends, the subagent ends `suspended` and the ask ends later, as the activity alone, in a run of its own.
- **Nesting.** `parentSubagentRunId` is the subagent that asked. That is the thread's agent's invocation, or **the sub-agent step the call named** (`parentStepId`) while open. For a nested ask it is **its own `sub-ask-<m>`**. The activity is attributed to that subagent.
- **The activity** (fields: [frames](../outbound/frames-agent-asks.md)): `text` is what was **asked**. Once ended it adds `answer?` (the asked agent's last words), `question?` (what it asks back), `artifacts?` and `error?`. `state` is `running`, then the outcome. All texts are **untrusted**. `canWrite` is present only when the person's role holds the asked agent to the `plan` tier ([ADR 0061](../../access-tier-v1.md)), and then it is `false`. It says what the person's role allows the agent, not what the agent did.
