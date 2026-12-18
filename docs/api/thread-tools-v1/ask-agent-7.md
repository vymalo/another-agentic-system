# A2A extension: thread tools (v1): ask_agent, part 7

Part 7 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

| Situation | Text |
|---|---|
| The agent is not mentioned in this job | "you can ask only the agents the person mentioned: a, b" |
| The agent is the asker or one of its own ask chain | "an agent cannot ask itself or an agent already in its chain" |
| The depth limit is reached | "asks are nested at most N deep" |
| The job's limit of asks is reached | "this job has used its N asks" |
| The thread's limit of running asks is reached | "N asks are already running; wait for one to finish" |
| The agent is no longer listed | "agent '<id>' is no longer listed" |
| The person may not invoke the agent (`agent.invoke`, checked again here) | "the person may not use that agent" |
| The registry cannot answer | "the agent list is unavailable; try again" |
| The caller's task is over | "this task is over" |
| The call key was used for another ask | "this callId was used for another ask" |

Next: [part 8](ask-agent-8.md).
