# AG-UI binding: Inbound: AG-UI → core input (continued) (13 of 13)

[All parts](../inbound-ag-ui-core-input-continued-2.md)

- **The state.** While a send is being retried against a sleeping agent the thread reads **`waking`** — a `RunAgentState` a
  client already renders, so nothing new is required of it.
- **The event.** One custom event, `vymalo.waking`, with `{ thread, since, attempt, wakeTimeoutSecs }`, so a client can say
  *why* it is waiting rather than showing a generic spinner.
- **The bound.** `agents.sleep.wakeTimeoutSecs` in `GET /api/config` ([config.md](../../config.md)); absent means this deployment
  does not wake agents and a client renders the ordinary `queued` state. Nothing here is required for a client to work.
- **The failure.** Past the bound the thread goes **`failed`** with a message a person can read — *"the agent did not wake
  within N seconds"* — never a silent hang and never a raw `503`. A **suspended** agent is refused by name, because a
  person suspended it and a retry will not help ([ADR 0096](../../../architecture/09-architecture-decisions.md), decision 6).
