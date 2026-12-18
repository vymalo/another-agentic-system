# toolServers: tools, agents and defaults

| Key | Type, default |
|---|---|
| `toolServers[].tools` | the server's own tool names, at least one, none (every tool the relay can expose). Each is `a-z A-Z 0-9 _ -`, not starting with `_`, and `<id>__<tool>` is at most 64 characters |
| `toolServers[].agents` | agent ids, at least one, none (every agent): the agents the server may be attached for; a thread whose agent is not listed cannot attach it (422). With no platform registry the ids must be agents of the agents file (exit 78 otherwise); with one, an id that matches no agent is a server nobody is offered |
| `toolServers[].defaultFor` | agent ids, at least one, none. The agents whose **new threads start with the server attached**, in the first commit, as if the person had picked it. A fork keeps what it copied and adds none; the person detaches it like any server. Each id must be one `agents` allows when `agents` is set, without repeats, and with no platform registry an agent of the agents file (exit 78 otherwise). An alias names its agent |
