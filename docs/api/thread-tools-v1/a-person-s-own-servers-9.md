# A2A extension: thread tools (v1): A person's own servers, part 9

Part 9 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

| Situation | `tools/list` | The agent gets from `tools/call` | Step | The definition |
|---|---|---|---|---|
| There is no place within 10 s (4 requests of the person, or 16 in the process, are in flight) | left out | `isError`: "the MCP server '<name>' is busy; the call did not run, try again" | `failed` | unchanged |
| The broker or the secret store is down, or the definitions cannot be read, or this deployment keeps no credentials | left out | `isError`: "the credential for the MCP server '<name>' could not be had now; the call did not run" (the id stands for the name when the definition is what cannot be read) | `failed` | unchanged |
| The egress guard refuses the server: today's lists, a refusal of the broker's own fetch, or **the address the name resolved to at the connection** | left out | `isError`: "the MCP server '<name>' is not reachable from here; the call did not run" (the same words for every rule) | `failed` | unchanged |
| The server was deleted between the read and the lease | left out | `isError`: "the MCP server '<name>' is no longer there; the call did not run" | `failed` | |

Next: [part 10](a-person-s-own-servers-10.md).
