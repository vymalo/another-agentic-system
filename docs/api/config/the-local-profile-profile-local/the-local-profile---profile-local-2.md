# The orchestrator's configuration file: The local profile (--profile local) (2 of 4)

[All parts](../the-local-profile-profile-local.md)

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
