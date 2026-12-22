# Every key: person signing and agents

| Key | Type, default |
|---|---|
| `person.signing.keys` | 1 to 8 `{ id, key }`. `id` is 1 to 64 of `A-Z a-z 0-9 . _ -`, unique. `key` is a **secret**: an Ed25519 private key as a PKCS#8 PEM block (`openssl genpkey -algorithm ed25519`). Every key is published |
| `person.signing.current` | the `id` of the key that signs; one of `keys` |
| `person.assertionTtlSecs` | 60 to 3600, `300` |
| `person.agents.<id>.leaseKey` | **secret**, at least 32 bytes, never the same as another secret of the file or another agent's. The key the agent sends as `Authorization: Bearer` to redeem the [lease](../../person-v1/the-lease.md) of a person's GitHub token. **An agent with no key cannot lease.** Needs `links.github` |
| `person.agents.<id>.claims` | a list, today only `github`: what the agent may be told beyond the pseudonym when its card asks. **An agent not named gets the pseudonym only** |

`person.subjectKey`, each `person.signing.keys[].key` and each `person.agents.<id>.leaseKey` are among the secrets the test `the_secrets_are_the_thirty_the_contract_names` (`crates/config/tests/schema.rs`) lists. An unusable key stops the process at startup, the error naming the key and never its text.
