# Identity: the lease of the person's GitHub token

Part of [the identity extension (v1)](../person-v1.md).

The last slice of [ADR 0064](../../architecture/09-architecture-decisions.md). A coder that must check what a person may do on GitHub asks the orchestrator for the person's token. The orchestrator hands it over for a short time, for one job, to no one else. This route is the only place it gives a token out. The token never appears in an event, export, frame or log.

The coder's side (ADR 0072) is built in adam-rs. Both halves run together in `cargo xtask dev e2e person`, against a mock GitHub. The coder redeems a lease but doesn't renew one. Up to the pinned release it also refuses an answer that holds `renewal`, so set `links.github.leaseRenewMaxSecs: 0` for it.

| Part | Holds |
|---|---|
| Orchestrator | the person's sealed tokens, the assertion's signing keys, and one lease key per agent that may lease (`person.agents.<id>.leaseKey`) |
| Agent | its own lease key, and the person's assertion that came with the job's message |

The lease key names the agent, and nothing in the request does. Two agents never share a key, and no lease key equals another secret of the file.

## The request

```text
POST {iss}/thread-tools/{threadId}/person/lease
Authorization: Bearer <the agent's lease key>
Content-Type: application/json

{"assertion": "<the assertion of the message of the job>"}
```

`{iss}` is `person.issuer`. The route sits on the thread-tools surface, beside the MCP endpoint. A `Host` header that surface does not accept gets `421`. The body holds only `assertion`, at most 8 KiB. Another member, or none, is `400`. Another media type is `415`, a larger body `413`.

Next: [checks](lease-checks.md), [answer and renewal](lease-answer.md), [refusals](lease-refusals.md).
