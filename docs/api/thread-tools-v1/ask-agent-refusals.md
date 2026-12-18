# Thread tools: `ask_agent` refusals

Part of [`ask_agent`](ask-agent.md).

A refusal is a result with `isError: true`, nothing written: the text alone, no `structuredContent`, word for word as below. One no row names (the registry's, a store that cannot answer) is "temporarily unavailable; try again".

| Situation | Text |
|---|---|
| The agent is not mentioned in this job | "you can ask only the agents the person mentioned: a, b" |
| The agent is the asker or in its chain | "an agent cannot ask itself or an agent already in its chain" |
| Depth limit reached | "asks are nested at most N deep" |
| The job's limit of asks | "this job has used its N asks" |
| The thread's limit of running asks | "N asks are already running; wait for one to finish" |
| The agent is no longer listed | "agent '<id>' is no longer listed" |
| The person may not invoke it (`agent.invoke`, checked again) | "the person may not use that agent" (the roles are not told) |
| The registry cannot answer | "the agent list is unavailable; try again" |
| The caller's task is over | "this task is over" |
| The call key was used for another ask | "this callId was used for another ask" |
| An earlier ask of the agent in this job ended with `form` | "<agent> is waiting for the person to answer a form it showed, and only the person can answer it: you cannot ask it again in this job. Tell the person that <agent> needs them, and that they can answer by talking to <agent> directly." |

More: [the `agent.invoke` row](ask-agent-invoke.md).
