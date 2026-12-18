# The orchestrator's configuration file: person (2 of 3)

[All parts](../person.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `person.signing.keys` | 1 to 8 entries of `{ id, key }`. `id` is 1 to 64 characters of `A-Z`, `a-z`, `0-9`, `.`, `_` and `-`, not used twice. `key` is a **secret**: an Ed25519 private key as a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`). Every key is published | none | now |
| `person.signing.current` | The `id` of the key that signs. It must name one of `keys` | none | now |
| `person.assertionTtlSecs` | 60 to 3600, `300`. Seconds an assertion lives | none | now |
| `person.agents.<id>.leaseKey` | **secret**, at least 32 bytes, never the same as another key of the file or as another agent's. The key the agent sends as `Authorization: Bearer` to redeem the [lease](../../person-v1/the-lease.md) of a person's GitHub token. **An agent with no key cannot lease.** It needs `links.github` | none | now |
| `person.agents.<id>.claims` | A list, today only `github`. What the agent may be told beyond the pseudonym, when its card asks. **An agent that is not named gets the pseudonym only** | none | now |
