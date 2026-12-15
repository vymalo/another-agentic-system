# The orchestrator's configuration file: person

This page is part of [The orchestrator's configuration file](../config.md).

## Every key (continued)

### `person`

*Built 2026-12-10 ([ADR 0064](../../architecture/09-architecture-decisions.md), slice 2 of 4).* Who the person is, as an agent that lists [`identity/v1`](../person-v1.md) is told it. The section is optional. **Without it, no agent is sent an assertion and no keys are served.** The file is read once at startup, so a change is a restart.

The section needs `threadTools.url` and `threadTools.secret`, because the keys are served on the thread-tools surface. Every role needs it: a worker signs, and the control plane serves the keys.

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `person.issuer` | An `http` or `https` URL with a host, no credentials, query, fragment or trailing slash. The `iss` of every assertion and the base of the keys' URL. By convention the same as `threadTools.url` | none | now |
| `person.subjectKey` | **secret**, at least 32 bytes, **never the same as `threadTools.secret`, its previous secret, or the sharing secrets**. The key the pseudonym is derived with. **Never rotated**: a new key is a new person to every agent | none | now |
| `person.signing.keys` | 1 to 8 entries of `{ id, key }`. `id` is 1 to 64 characters of `A-Z`, `a-z`, `0-9`, `.`, `_` and `-`, not used twice. `key` is a **secret**: an Ed25519 private key as a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`). Every key is published | none | now |
| `person.signing.current` | The `id` of the key that signs. It must name one of `keys` | none | now |
| `person.assertionTtlSecs` | 60 to 3600, `300`. Seconds an assertion lives | none | now |
| `person.agents.<id>.leaseKey` | **secret**, at least 32 bytes, never the same as another key of the file or as another agent's. The key the agent sends as `Authorization: Bearer` to redeem the [lease](../person-v1/the-lease.md) of a person's GitHub token. **An agent with no key cannot lease.** It needs `links.github` | none | now |
| `person.agents.<id>.claims` | A list, today only `github`. What the agent may be told beyond the pseudonym, when its card asks. **An agent that is not named gets the pseudonym only** | none | now |

`person.subjectKey`, each `person.signing.keys[].key` and each `person.agents.<id>.leaseKey` are more of the secrets of the contract, which `the_secrets_are_the_twenty_nine_the_contract_names` in `crates/config/tests/schema.rs` lists. A key that is not usable stops the process at startup with an error that names the key and never its text.

To rotate a signing key, add the new key to `keys`, make it `current`, and deploy. Agents fetch the keys again within minutes. Take the old key out after the longest assertion it signed has expired, which is `assertionTtlSecs` later.

The accounts a person links are the [`links`](links.md) section. The lease key of each agent (built 2026-12-14, the last slice of [ADR 0064](../../architecture/09-architecture-decisions.md)) names the agent that redeems a lease. Its requests are rate limited and its leases can be renewed: see [`links.github`](links.md). To rotate one, give the agent the new key and deploy: the old one stops working at the restart.

```yaml
person:
  issuer: https://orchestrator.example.com
  subjectKey: { file: /run/secrets/person-subject }
  signing:
    current: k1
    keys:
      - { id: k1, key: { file: /run/secrets/person-signing-k1 } }
  agents:
    coder:
      claims: [github]
      leaseKey: { file: /run/secrets/person-lease-coder }
```
