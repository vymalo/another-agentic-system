# The orchestrator's configuration file: person (1 of 3)

[All parts](../person.md)

## Every key (continued)

### `person`

*Built 2026-12-10 ([ADR 0064](../../../architecture/09-architecture-decisions.md), slice 2 of 4).* Who the person is, as an agent that lists [`identity/v1`](../../person-v1.md) is told it. The section is optional. **Without it, no agent is sent an assertion and no keys are served.** The file is read once at startup, so a change is a restart.

The section needs `threadTools.url` and `threadTools.secret`, because the keys are served on the thread-tools surface. Every role needs it: a worker signs, and the control plane serves the keys.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `person.issuer` | An `http` or `https` URL with a host, no credentials, query, fragment or trailing slash. The `iss` of every assertion and the base of the keys' URL. By convention the same as `threadTools.url` | none | now |
| `person.subjectKey` | **secret**, at least 32 bytes, **never the same as `threadTools.secret`, its previous secret, or the sharing secrets**. The key the pseudonym is derived with. **Never rotated**: a new key is a new person to every agent | none | now |
