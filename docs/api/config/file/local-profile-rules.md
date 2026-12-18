# The rules of auth.mode internal

They hold with or without the flag, because they make an unauthenticated listener safe.

- **Every listener of the process is a loopback address.** That covers `server.listen`, `server.internal.listen` (default `0.0.0.0:8081`) and `server.agentListener.listen` (default `0.0.0.0:8082`), which are surfaces of the same process. Otherwise it is exit 78 naming the address and the missing authenticator.
- **`server.environment` may not be `production`** (default `development`). That key keeps a file copied into a deployment from starting an unauthenticated server: **never set this mode in a deployment's file**.
- **The API refuses a request whose `Host` is not its own** (`127.0.0.1:<port>`, `[::1]:<port>`, `localhost:<port>`, the bound address) with `421 host_not_allowed`, before CORS, identity and any route. A page of a foreign origin can reach `127.0.0.1` by **DNS rebinding**, and `Host` is the one thing it cannot forge. The rule sees the **bind**: **a proxy in front of the loopback makes the API public**.
- **A file that lists `auth.roles` must name one in `auth.defaultRole`.** The one local user has no token and so no token's roles; without a default every route but `/api/me` is a 403. The file is refused naming both keys.
