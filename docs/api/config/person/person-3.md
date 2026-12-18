# The orchestrator's configuration file: person (3 of 3)

[All parts](../person.md)

`person.subjectKey`, each `person.signing.keys[].key` and each `person.agents.<id>.leaseKey` are more of the secrets of the contract, which `the_secrets_are_the_thirty_the_contract_names` in `crates/config/tests/schema.rs` lists. A key that is not usable stops the process at startup with an error that names the key and never its text.

To rotate a signing key, add the new key to `keys`, make it `current`, and deploy. Agents fetch the keys again within minutes. Take the old key out after the longest assertion it signed has expired, which is `assertionTtlSecs` later.

The accounts a person links are the [`links`](../links.md) section. The lease key of each agent (built 2026-12-14, the last slice of [ADR 0064](../../../architecture/09-architecture-decisions.md)) names the agent that redeems a lease. Its requests are rate limited and its leases can be renewed: see [`links.github`](../links.md). To rotate one, give the agent the new key and deploy: the old one stops working at the restart.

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
