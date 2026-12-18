# Schedules (v1): firings of agent-kept schedules

Part of [A person's schedules (v1)](../schedules-v1.md); the rest is on [agent-kept schedules](agent-kept.md).

Each is an ordinary task at the agent in context `schedule/<id>@<due>`. The agent already ran it, so the prompt is never re-sent. The schedule worker reads the agent's tasks with `ListTasks`. It tells each finished one to the thread: the prompt as a `user_message` with `origin: "schedule"`, then the answer as an `agent_message`. The thread is `done`. A firing still running is told when it ends.

The read is bounded: a card and up to four pages of `ListTasks` per agent every 30 s, looking back 24 hours. After longer downtime, older firings are missing from the thread though the agent ran them. The key `schedule:<id>:<due>` makes a repeat a no-op, from any replica.

| The agent says | The answer |
|---|---|
| `invalid params` (interval or prompt refused) | 422 `agent_refused`, `at: timetable` |
| `unsupported operation` (its cap) | 409 `too_many_schedules` |
| anything else | The agent's error, nothing stored |

An agent keeps every schedule of the orchestrator under one caller, so its cap per caller is shared by all people. Its `minIntervalSecs` and `maxPromptBytes` come back as `agent_refused`.
