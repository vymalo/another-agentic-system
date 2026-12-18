---
sidebarTitle: "Main thread (v1)"
---

# Main thread (v1): one long chat for each Kombi

- **Status:** built in the orchestrator. It carries the app's decision that a Kombi is one long-running chat.
- **Covers:** the `main` flag of a thread, the procedure `openMainThread`, and what is not built yet.

## The rule

Each person has at most one **main thread** with each agent. It is an ordinary thread of the person's orchestrator with `"main": true` on the thread read. The store holds the rule: a unique index on the owner and the agent, so a second create for the pair returns the first, a racing twin included.

| Question | Answer |
|---|---|
| Who owns it? | The person. A shared or marketplace Kombi gives each person a main thread of their own. |
| When is it made? | By the first call of `openMainThread` for the agent, which the app makes when the person opens the Kombi or sends the first message. |
| What does it hold when made? | No event. Its state is `done` until the person's first message, which starts the next job as on any thread. |
| What nests under it? | A fork and a helper session. They are ordinary threads (`nestedUnder`, `childOf`) and never `main`. |
| Can it change? | `main` is fixed at creation. Deleting the thread lets the next open make a new one. |
| Does the log end? | No. The orchestrator keeps the whole log, and search reads it. |

## `openMainThread`

`POST /api/agents/{agentId}/main-thread`, procedure `openMainThread(agentId: String): Thread`. No body.

| Answer | Meaning |
|---|---|
| `201` | The thread, made by this call (the procedure transport answers `200` for both). |
| `200` | The thread the person had. |
| `404` | The agent is unknown to the person. Nothing is written. |
| `403` | The person may not invoke the agent, or may not write threads. Nothing is written. |

An agent name that is an alias answers for its canonical agent. The call is the person's own: no other person's thread is ever named. It makes the thread under the agent's gate and on the person's own agent, as a first message does, and counts toward a `threads` limit only when it makes one.

## Not built yet

The engine summarises old turns so the window does not fill. That is the engine's work. **TODO:** until it lands, the log and the window grow together; the orchestrator keeps the whole log either way.
