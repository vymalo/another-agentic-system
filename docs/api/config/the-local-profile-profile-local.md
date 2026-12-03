# The orchestrator's configuration file: The local profile (--profile local)

This page is part of [The orchestrator's configuration file](../config.md).

## The local profile (`--profile local`)

[ADR 0099](../../architecture/09-architecture-decisions.md) decision 2 (slice T1, built
2026-11-29): the **same binary** as a headless server on a person's own computer. `--profile local` sets three keys and
nothing else, so the person's database, agents and models stay their configuration's, in this file or in the variables.

| Key the profile sets | Value | Why |
|---|---|---|
| `server.listen` | `127.0.0.1:8080` | The loopback listener, the only one that may serve without an authenticator (decision 6) |
| `server.role` | `all` | One local process: the API and the dispatcher in it |
| `auth.mode` | `internal` | No sign-in: every request is the one local user, `local@localhost` |

It is a layer of defaults **under** the file, and a promise about the process:

- **A key the file leaves out** is filled with the value above. `LISTEN_ADDR` and `ORCH_ROLE` stay process overrides and
  win over the profile, as they win over the file; the rules below then refuse what the profile cannot be.
- **A key the file names with another value is refused** (exit 78, naming the key and both values, never a secret):
  `server.listen: --profile local sets 127.0.0.1:8080 and the configuration file sets 0.0.0.0:9000: …`. Drop the key, or
  drop the flag: a profile is not a default a file changes silently. A file that names the profile's own values is fine.
- **`--profile` takes no command**, as `--print-config` does not.
- **The home is Postgres.** `database.url` is still required: this binary has no SQLite store yet (ADR 0076's R2 built
  `orch-store-sqlite`, and no `bin/orchestrator` depends on it), so the local profile needs a local Postgres — the ADR's
  own caveat, "a poor laptop story". `AGENTS_FILE` (or a registry) is still required: the profile sets no agents.

`orchestrator --profile local --print-config` shows exactly what it would run with. The rules of `auth.mode: internal`
hold with or without the flag, because they are what makes an unauthenticated listener safe:

- **Every listener of the process is a loopback address.** This holds for `server.listen` (exit 78, naming the address
  and the missing authenticator). It also holds for **`server.internal.listen`** (default `0.0.0.0:8081`) and
  **`server.agentListener.listen`** (default `0.0.0.0:8082`). The run routes and the agents' listener are surfaces of the
  same process, and this mode's premise is that nothing outside the machine reaches it.
- **`server.environment` may not be `production`** — and its default is `development`. That key is the guard that keeps
  a file copied into a deployment from starting an unauthenticated server, so **never set this mode in a deployment's
  file**: `production` refuses it (exit 78).
- **The API refuses a request whose `Host` is not its own** — `127.0.0.1:<port>`, `[::1]:<port>`, `localhost:<port>`, the
  address the process was bound to among them — with `421 host_not_allowed`, before CORS, before identity and before any
  route. A browser on the same machine reaches `127.0.0.1` from a page of a foreign origin through **DNS rebinding**, and
  the `Host` is the one thing such a page cannot forge. The rule sees the **bind**, not what forwards to it: **a proxy in
  front of the loopback makes the API public**, and nothing in this file stops it.
- **A file that lists `auth.roles` must name one of them in `auth.defaultRole`**: the one local user has no token and so
  no token's roles, and a file that lists roles without a default leaves them with none — every route but `/api/me` a
  403. The file is refused naming both keys.
