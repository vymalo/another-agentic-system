# The orchestrator's configuration file: toolServers (3 of 15)

[All parts](../toolservers.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `toolServers[].tools` | list of the server's own tool names, at least one, none (every tool the relay can expose). Each is `a-z A-Z 0-9 _ -`, not starting with `_`, and `<id>__<tool>` is at most 64 characters | — | now |
| `toolServers[].agents` | list of agent ids, at least one, none (every agent). The agents the server may be attached for: a thread whose agent is not listed cannot attach it (422). With no platform registry the ids must be agents of the agents file (exit 78 otherwise); with one they cannot all be known at startup, and an id that matches no agent is a server nobody is offered | — | now |
|  `toolServers[].defaultFor` | list of agent ids, at least one, none (no thread). The agents whose **new threads start with the server attached**, in the first commit, as if the person had picked it: a fork keeps the set it copied and adds none, and the person detaches it like any server. Each id must be one `agents` allows when `agents` is set, without repeats, and with no platform registry an agent of the agents file (exit 78 otherwise). An alias names its agent. | — | now  |
