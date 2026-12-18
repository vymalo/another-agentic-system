# The orchestrator's configuration file: userToolServers (11 of 15)

[All parts](../usertoolservers.md)

A person attaches a server of their own, once it is `ready`, to a thread of theirs (`putThreadTools`). The relay then calls it for the agent with a **fresh credential for every list and every call**. Its client judges the URL and the address of every connection with these same rules ([`thread-tools-v1.md`](../../thread-tools-v1/a-person-s-own-servers.md#a-persons-own-servers)). That needs the build's Cargo feature `tool-relay` (on by default) and a process that serves routes (`all` or `control-plane`). Without the feature the servers can be attached and give an agent no tools, and the process says so at startup.
