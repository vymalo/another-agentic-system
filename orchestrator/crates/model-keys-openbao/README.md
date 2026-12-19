# orch-model-keys-openbao

The write-only vault of a person's own model key: the `ModelKeyVault` port over OpenBao KV v2.

A person may keep a key of a model provider (OpenAI, Anthropic, ...) with the deployment, so that their own Kombis and their own chats call the provider on it, at their own cost. The key is written once and never read back. This crate is the orchestrator's half of that rule: it can write, and it has no way to read.

| Call | Request | Does |
|---|---|---|
| `write` | `POST /v1/<mount>/data/<prefix>/<person>/model-keys/<provider>` | Writes the key as a new version and answers the version. The version before it stays, so a replacement that fails its check leaves the old key serving. |
| `destroy` | `PUT /v1/<mount>/destroy/<path>` | Destroys one version. Idempotent. |
| `delete` | `DELETE /v1/<mount>/metadata/<path>` | Deletes every version and the metadata. Idempotent. |

There is no `read` and no `list`: the port has none, the adapter sends none, and a test fails on any `GET` or `LIST` it sends. [The policy the owner adds](docs/openbao-policy.md) grants the orchestrator's role `create`, `update` and `delete` on these paths and no `read`. The model gateway reads with a role of its own that cannot write.

The login is the pod's Kubernetes login, or a token the caller holds for a development OpenBao. A token that OpenBao no longer accepts is replaced once. No error holds a URL, a path, a token or a key: every failure is `Unavailable` (it may pass) or `Refused` (the deployment's fault). A person id that is not a safe path segment is refused before any request.

Tests: `cargo test -p orch-model-keys-openbao`. They run against an in-process stand-in of KV v2 and the Kubernetes login, written from OpenBao's documented API. The in-memory fake in `orch-ports` (`MemoryModelKeys`) is the same port for the tests of the layers above.
