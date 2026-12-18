# Every key: person

*Built 2026-12-10* ([ADR 0064](../../../architecture/09-architecture-decisions.md), slice 2 of 4). Who the person is, as an agent that lists [`identity/v1`](../../person-v1.md) is told it. Optional: **without it, no agent is sent an assertion and no keys are served.** Read once at startup. The section needs `threadTools.url` and `secret`, because the keys are served on the thread-tools surface. Every role needs it (a worker signs, the control plane serves the keys).

| Key | Type, default |
|---|---|
| `person.issuer` | `http(s)` URL with a host, no credentials, query, fragment or trailing slash. The `iss` of every assertion and the base of the keys' URL; by convention `threadTools.url` |
| `person.subjectKey` | **secret**, at least 32 bytes, **never the same as `threadTools.secret`, its previous secret or the sharing secrets**. The key the pseudonym is derived with. **Never rotated**: a new key is a new person to every agent |

The Helm chart renders this section from `orchestrator.person` ([chart page](../../../../deploy/chart/person.md)). It is off by default, and each key is an AWS property read as a file.
