# The agents' listener

The agents call the orchestrator for the thread tools (`/thread-tools/{threadId}/mcp`, `thread-tools/v1`) with the thread token the orchestrator gave them. `server.agentListener` serves them on **their own port**, and [the model relay](../agents/model-relay.md) too when it is on. It serves nothing else: no resource API, AG-UI, probe or identity layer. `server.listen` then no longer serves them.

```yaml [orchestrator.yaml]
server:
  listen: 0.0.0.0:8080                  # the edge only: the API and AG-UI
  surfaces: [agui, thread-tools]
  agentListener:
    listen: 0.0.0.0:8082                # the agents only: the thread tools
threadTools:
  url: http://orchestrator:8082         # what the agents are told to call; no base path here
  secret: { file: /run/secrets/orchestrator/thread-tools-secret }
  allowedHosts: ["orchestrator:8082"]
```

**Why a port of its own.** With `auth.mode` `edge` or `jwt_or_edge` the orchestrator takes [the edge's stamp](../sign-in/edge-stamp.md) as the person. A stamp is a header anyone who reaches the port can write. The orchestrator cannot tell the edge from another caller, so the network must. The deployment admits only the edge's pods to `server.listen` and only the agents' pods to this port. An agent that writes a stamp here gains nothing: nothing here reads one.
