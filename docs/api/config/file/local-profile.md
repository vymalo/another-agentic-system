# The local profile (--profile local)

[ADR 0099](../../../architecture/09-architecture-decisions.md) decision 2: the **same binary** as a headless server on a person's own computer. `--profile local` sets three keys and nothing else. The person's database, agents and models stay their configuration's.

| Key the profile sets | Value | Why |
|---|---|---|
| `server.listen` | `127.0.0.1:8080` | the loopback listener, the only one that may serve without an authenticator (decision 6) |
| `server.role` | `all` | one local process: the API and the dispatcher |
| `auth.mode` | `internal` | no sign-in: every request is the one local user, `local@localhost` |

It is a layer of defaults **under** the file:

- A key the file leaves out gets the value above. `LISTEN_ADDR` and `ORCH_ROLE` stay process overrides and win over the profile; the rules below then refuse what the profile cannot be.
- **A key the file names with another value is refused** (exit 78, naming the key and both values, never a secret): `server.listen: --profile local sets 127.0.0.1:8080 and the configuration file sets 0.0.0.0:9000`. A file that names the profile's own values is fine.
- `--profile` takes no command, as `--print-config` does not.
- **The home is Postgres.** `database.url` is still required (no SQLite store is wired into the binary yet, ADR 0076's R2). `AGENTS_FILE` or a registry is still required.

`orchestrator --profile local --print-config` shows what it would run with.
