# Thread history: capability and the public route

Part of [thread history pages](../history.md).

**A 404 of the history route is not "the thread is not there".** An orchestrator that does not serve the route answers it too. So the web opens the thread by the replay, and the connect stream says whether the thread is there.

**The presence of `ui.history` in `GET /api/config` is the capability.** Only a process that mounts the AG-UI surface on a role that serves routes serves it (`orchestrator/bin/orchestrator/src/config/root.rs`, `Config::public_config`). An orchestrator without the route, an older one, or a worker leaves it out. A client then falls back to the connect stream from the first event.

**A reader with no session does not learn it.** `GET /api/config` is behind the identity layer. The signed-in client holds a refused request for a sign-in, so the web does not read it through that client. On a public link with no sign-in the web has the defaults at once, with no `ui.history`. It replays the log through the public connect route.

`getPublicSharedThreadHistory` is served, limited and tested for a client that knows the route is there. The web will use it when the configuration has a public twin (not built). The `ui.clientCache` key of [ADR 0060](../../architecture/09-architecture-decisions.md) is not built.
