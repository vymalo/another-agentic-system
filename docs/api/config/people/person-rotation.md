# person: rotation and an example

**To rotate a signing key**, add the new key, make it `current`, deploy. Agents fetch the keys again within minutes. Remove the old key after the longest assertion it signed has expired (`assertionTtlSecs` later). **To rotate a lease key**, give the agent the new one and deploy: the old one stops at the restart. Rate limits and renewal of leases are in [`links.github`](links.md).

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
