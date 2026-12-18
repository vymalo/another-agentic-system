# A2A extension: thread tools (v1): A person's own servers, part 10

Part 10 of [A2A extension: thread tools (v1): A person's own servers](a-person-s-own-servers.md).

| Situation | `tools/list` | The agent gets from `tools/call` | Step | The definition |
|---|---|---|---|---|
| Detached, deleted, not the owner's, the feature off, or a relay with no client for them | not listed | JSON-RPC `-32602` | none | |
| Anything else the server does (unreachable, no answer in time, a JSON-RPC error, `isError`, over 256 KiB, a call the agent drops) | | the rows of the table above | | |

Next: [part 11](a-person-s-own-servers-11.md).
