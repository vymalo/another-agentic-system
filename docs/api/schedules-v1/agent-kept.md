# Schedules (v1): schedules the agent keeps

Part of [A person's schedules (v1)](../schedules-v1.md). An agent whose live card lists `https://agents.vymalo.com/a2a/extensions/schedules/v1` can keep the schedule itself. The orchestrator then makes it **at the agent** and arms no timer. It keeps one row: the schedule id, owner, agent, the agent's id for it and the thread.

`POST /api/schedules` takes an optional `source`. The card is read on each call, never cached.

| `source` | Result |
|---|---|
| absent | `agent` if the card lists the extension on this call, else `orchestrator` (also when the card cannot be read) |
| `orchestrator` | Always the orchestrator |
| `agent` | The agent, or **422 `agent_schedules_not_offered`** with nothing stored |

Always `orchestrator`: an agent provisioned per person, and an agent on the compact wire.

- **List and read.** The orchestrator asks the agent for the caller's own schedules and fills `nextDue` and `lastFired`. If the agent cannot answer, they are absent and the listing still succeeds.
- **Delete.** At the agent first, then the row. An unreachable agent gives its error (502 or 503) and the row stays. A card that no longer lists the extension gives 422 `agent_schedules_not_offered`, row kept. An agent that holds no such schedule counts as deleted.

Firings and the agent's refusals: [agent firings](agent-firings.md).
