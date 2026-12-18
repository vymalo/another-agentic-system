# An agent that is asleep

An agent whose deployment scales to zero while idle is **woken** by the platform (a held request or a `503` with `Retry-After`, ADR 0096). The **stream is unaffected**: it is a projection of the log, so a client's connection stays open with no new events while the agent is at zero. What a client sees is what a **dispatch** is doing.

- **State.** While a send is retried against a sleeping agent the thread reads **`waking`**, a `RunAgentState` a client already renders.
- **Event.** One custom event, `vymalo.waking`, `{ thread, since, attempt, wakeTimeoutSecs }`, so a client can say *why* it waits.
- **Bound.** `agents.sleep.wakeTimeoutSecs` in `GET /api/config` ([config](../../config.md)). Absent means this deployment does not wake agents and a client renders the ordinary `queued` state.
- **Failure.** Past the bound the thread goes **`failed`** with a readable message, "the agent did not wake within N seconds": never a silent hang and never a raw `503`. A **suspended** agent is refused by name, because a person suspended it and a retry will not help (ADR 0096, decision 6).
