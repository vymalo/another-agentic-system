# A2A extension: thread tools (v1): ask_agent, part 8

Part 8 of [A2A extension: thread tools (v1): ask_agent](ask-agent.md).

| Situation | Text |
|---|---|
| An earlier ask of the agent in this job ended with `form` | "<agent> is waiting for the person to answer a form it showed, and only the person can answer it: you cannot ask it again in this job. Tell the person that <agent> needs them, and that they can answer by talking to <agent> directly." |

### Limits

| Limit | Default | Range | Configuration |
|---|---|---|---|
| Depth: the asked agent's depth is its asker's plus 1; the addressed agent is 0 | **2** | 1 to 4 | `asks.maxDepth` |
| Asks per job | **16** | 1 to 64 | `asks.maxPerJob` |
| Asks running at once per thread | **4** | 1 to 16 | `asks.maxRunning` |
| Timeout of an ask | **1800 s** | 10 to 7200 | `asks.timeoutSecs` |
| `message` | 16,000 characters | fixed | |

Next: [part 9](ask-agent-9.md).
