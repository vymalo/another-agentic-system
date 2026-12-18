# The orchestrator's configuration file: The local profile (--profile local) (1 of 4)

[All parts](../the-local-profile-profile-local.md)

## The local profile (`--profile local`)

[ADR 0099](../../../architecture/09-architecture-decisions.md) decision 2 (slice T1, built
2026-11-29): the **same binary** as a headless server on a person's own computer. `--profile local` sets three keys and
nothing else, so the person's database, agents and models stay their configuration's, in this file or in the variables.

| Key the profile sets | Value | Why |
|---|---|---|
| `server.listen` | `127.0.0.1:8080` | The loopback listener, the only one that may serve without an authenticator (decision 6) |
| `server.role` | `all` | One local process: the API and the dispatcher in it |
| `auth.mode` | `internal` | No sign-in: every request is the one local user, `local@localhost` |

It is a layer of defaults **under** the file, and a promise about the process:
