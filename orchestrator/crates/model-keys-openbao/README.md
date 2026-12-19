# orch-model-keys-openbao

The write-only vault of a person's own model key. It implements the `ModelKeyVault` port over OpenBao KV v2.

A person may keep a key of a model provider (OpenAI, Anthropic, ...) with the deployment. Their own Kombis and their own chats then call the provider on it, at their own cost. The orchestrator writes the key once and never reads it back. This crate is the orchestrator's half of that rule: it can write, and it has no way to read.

| Call | Request | Does |
|---|---|---|
| `write` | `POST /v1/<mount>/data/<prefix>/<vault id>/model-keys/<provider>` | Writes the key as a new version and answers the version. The version before it stays. A replacement that fails its check leaves the old key serving. |
| `destroy` | `PUT /v1/<mount>/destroy/<path>` | Destroys one version. Idempotent. |
| `delete` | `DELETE /v1/<mount>/metadata/<path>` | Deletes every version and the metadata. Idempotent. |
| `erase_person` | `DELETE` of each named provider's metadata | Erases a person. The caller names every provider the person ever had. |

The port has no `read` and no `list`. The adapter sends none. A test fails on any `GET` or `LIST` it sends. [The policy the owner adds](docs/openbao-policy.md) gives the orchestrator's role `create`, `update` and `delete` on these paths and no `read`. The model gateway reads with a role of its own that cannot write.

The login is the pod's Kubernetes login. A development OpenBao may take a token the caller holds instead. When OpenBao stops accepting a token, the adapter logs in once more.

No error holds a URL, a path, a token or a key. Every failure is `Unavailable` (it may pass) or `Refused` (the deployment's fault).

The adapter names a person by an opaque vault id of 32 hex digits, never by their own id. It refuses any other id before it sends a request. It refuses an `http://` address unless the configuration sets `allow_insecure`, which is for a development OpenBao. It builds the key's request body in a buffer that it wipes on drop.

Tests: `cargo test -p orch-model-keys-openbao`. They run against an in-process stand-in of KV v2 and the Kubernetes login, written from OpenBao's documented API. The in-memory fake in `orch-ports` (`MemoryModelKeys`) serves the same port for the tests of the layers above.
