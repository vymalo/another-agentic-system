# The orchestrator's configuration file: toolServers (4 of 15)

[All parts](../toolservers.md)

**toolServers[].defaultFor (more):** **`defaultFor: ["*"]` means every agent**. Agents a platform registry adds later and a person's own agent are included. Still, only the ones `agents` allows get it (it can sit with `agents` and without it). `*` stands alone and is refused beside an id (exit 78), and it needs no agent of the agents file. A new thread of any agent that is allowed gets the server. A child session starts with no thread server of its own. An agent asked from a thread is offered the servers attached to that thread that it may use. Its tools say `eager` when `defaultFor` covers it. The default is applied once, when a thread is created. An explicit list of servers in the first message adds to it and cannot cancel it. The person detaches afterwards. Each tool of the server says `loading: "eager"` to those agents (`thread-tools/v1`). So an agent that starts lean keeps it in its first request beside its tool loader ([the `_meta` table](../../thread-tools-v1/attached-servers-and-the-relay-slice-8.md#attached-servers-and-the-relay-slice-8))

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].timeoutSecs` | 1 to 600, `120`; the longest one call may take | — | now |
