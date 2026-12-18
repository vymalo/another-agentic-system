# Thread tools: `secret_collect` codes and guarantees

Part of [`secret_collect`](secret-collect.md).

**Codes**, each a tool error (`isError: true`), never a protocol error:

- `not_main_caller`: not the addressed agent, checked before the arguments are read.
- `invalid`: a missing, mistyped or unknown member, a name the vault refuses, or another provider.
- `key_malformed`: the shape. `key_rejected`: the provider's own no.
- `unavailable`: the provider could not be asked, the vault could not keep a proved key, or the call was cut off after 30 seconds. A retry can help.

**Nothing of the key is kept outside the vault.** No response, step, event or log line holds the value. The arguments move into a buffer that is wiped when the call ends, and the material wipes its own copy. Nothing formats a value into an error or log.

**A second call is a second version.** The tool is not idempotent: the same name and key written again is `#v2`, and earlier versions stay readable for 24 hours (`VaultStore`'s `SUPERSEDED_GRACE`). An agent unsure its last call landed reads the thread rather than sending the key again.

**Not built here.** The composition root that mounts the tool with a real `KeyProver` is a later slice. It is an HTTP adapter calling each provider's own read with the key: `GET /v1/models` for an OpenAI-compatible server, `GET /user` for GitHub. Today the port, the refusing `NoKeyProver` and the testkit's fake exist. A deployment mounting the tool over `NoKeyProver` refuses every key rather than save one unproved.
