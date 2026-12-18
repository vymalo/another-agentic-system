# Thread tools: a person's server, busy, unreachable or unavailable

Part of [when a call fails](own-servers-errors.md). Every failed call is a `failed` step.

| Situation | `tools/list` | The agent gets | The definition |
|---|---|---|---|
| No place within 10 s | Left out | "the MCP server '<name>' is busy; the call did not run, try again" | Unchanged |
| The broker or secret store is down, definitions unreadable, or no credentials kept here | Left out | "the credential for the MCP server '<name>' could not be had now; the call did not run" (the id stands for the name when the definition is unreadable) | Unchanged |
| The egress guard refuses: today's lists, a refusal of the broker's own fetch, or the address the name resolved to at connection | Left out | "the MCP server '<name>' is not reachable from here; the call did not run" (same words for every rule) | Unchanged |

**The hint.** `attached` tells the servers the deployment lists, not a person's own (their tools are in `tools/list`, the truth). Whether it should name them is an open point of the ADR.
