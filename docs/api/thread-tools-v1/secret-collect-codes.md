# Thread tools: `secret_collect` codes and guarantees

Part of [`secret_collect`](secret-collect.md).

**Codes**, each a tool error (`isError: true`), never a protocol error: `not_main_caller` (not the addressed agent: checked before the arguments are read), `invalid` (a missing, mistyped or unknown member, a name the vault refuses, another provider), `key_malformed` (the shape), `key_rejected` (the provider's own no), `unavailable` (the provider could not be asked, the vault could not keep a proved key, or the call was cut off after 30 seconds: a retry can help).

**Nothing of the key is kept outside the vault.** No response, step, event or log line holds the value: the arguments move into a buffer wiped when the call ends, the material wipes its own copy, and nothing formats a value into an error or log. `tests/secret_collect_logs.rs` captures every TRACE line with a canary.

**A second call is a second version.** The tool is not idempotent: the same name and key written again is `#v2`, and earlier versions stay readable for 24 hours (`VaultStore`'s `SUPERSEDED_GRACE`). An agent unsure its last call landed reads the thread rather than sending the key again.

**Not built here.** The composition root that mounts the tool with a real `KeyProver` (an HTTP adapter calling each provider's own read with the key: `GET /v1/models` for an OpenAI-compatible server, `GET /user` for GitHub) is a later slice. Today the port, the refusing `NoKeyProver` and the testkit's fake exist, and a deployment mounting the tool over `NoKeyProver` refuses every key rather than save one unproved.
