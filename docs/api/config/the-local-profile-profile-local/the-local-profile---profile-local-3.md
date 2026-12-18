# The orchestrator's configuration file: The local profile (--profile local) (3 of 4)

[All parts](../the-local-profile-profile-local.md)

- **Every listener of the process is a loopback address.** This holds for `server.listen` (exit 78, naming the address
  and the missing authenticator). It also holds for **`server.internal.listen`** (default `0.0.0.0:8081`) and
  **`server.agentListener.listen`** (default `0.0.0.0:8082`). The run routes and the agents' listener are surfaces of the
  same process, and this mode's premise is that nothing outside the machine reaches it.

- **`server.environment` may not be `production`** — and its default is `development`. That key is the guard that keeps
  a file copied into a deployment from starting an unauthenticated server, so **never set this mode in a deployment's
  file**: `production` refuses it (exit 78).
