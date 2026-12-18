# The orchestrator's configuration file: cloudAgents (1 of 8)

[All parts](../cloud-agents.md)

## Every key (continued)

### `cloudAgents`

A person's own cloud agents ([ADR 0131](../../../architecture/09-architecture-decisions.md)): agents a person makes,
lists and deletes from the app. **Absent is off.** Nothing changes, and `--print-config` prints nothing of it.

The section needs a `provisioner` section. A cloud agent is made on the platform through that section's URL and
credentials.

**No limit by default.** Without `limit`, a create carries no limit, and the platform's own setting applies. The
platform has none by default either.
