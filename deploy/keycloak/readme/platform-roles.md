# The dashboard's roles

Part of the [Keycloak README](../README.md). The Platform API checks single permissions, each a client role of `another-agentic` named `platform:<area>.<verb>` (ADR 0045). People hold composite roles that bundle them. No group gets the first two: assign them yourself.

| Role | Holds |
|---|---|
| `platform-viewer` | `agents.read`: read the dashboard |
| `agent-editor` | the above, `agents.write`, `models.write`, `toolproviders.write` |
| `admin` | every `platform:` permission, so `agentic-admins` too, on a fresh import |

`secrets.pick` lists the offered secret keys by name, never a value. Naming one in a write sends that key to what the object configures, such as a model's address. So only `admin` holds it. An editor cannot save an agent, model or tool server whose form names a secret key: the Platform API answers 403 with `platform:secrets.pick`. An administrator can.

## A realm that already has `admin`

The partial import skips a role that exists, so `admin` gains nothing. To give administrators the dashboard, open *Clients → another-agentic → Roles → admin*. Add the `platform:` roles as associated roles. The console labels are from memory (*unverified*).

The two permissions for agents of one owner belong to workloads, not people, and are no role here.
