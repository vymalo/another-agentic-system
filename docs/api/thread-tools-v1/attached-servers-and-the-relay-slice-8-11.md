# A2A extension: thread tools (v1): Attached servers and the relay (slice 8), part 11

Part 11 of [A2A extension: thread tools (v1): Attached servers and the relay (slice 8)](attached-servers-and-the-relay-slice-8.md).

  | Member | Meaning |
  |---|---|
  | `callId` | The agent's own id for this call, **stable across a retry of the same call** (adam-rs journals it, so a step retried after its lease expired sends the same one). The step the orchestrator reports takes its id from it, so a retry reports the same step again, not a second one. For `ask_agent` it is the [dedupe key](ask-agent-12.md#dedupe-by-call-key) |
  | `parentStepId` | The [`steps/v1`](../steps-v1.md) id (the agent's own, as it reported it) of the step this call runs under. The orchestrator's step nests under it. Absent: under the caller's top, the agent's invocation (or the ask's step, for an asked agent) |

  A relayed call is **at least once** on a retry: the orchestrator does not hold a result, so a retried call of a tool with
  side effects is made again upstream. Whether that is safe is the tool's, as for any MCP client that retries.

Next: [The step of a call](attached-servers-and-the-relay-slice-8-12.md).
