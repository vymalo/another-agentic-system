# Thread tools: the order of `secret_collect`

Part of [`secret_collect`](secret-collect.md).

**Order.**

1. The arguments are read. The name must be a vault name and the provider one of the three (`invalid`).
2. The value's shape is checked against that provider in one place (`orch_ports::check_format`). That means the provider's prefixes and length, no white space, and at most 4096 bytes. A bad shape is `key_malformed`.
3. The provider is asked once, with the key, by the `KeyProver` port. The codes are `key_rejected` when it says the key is not its own and `unavailable` when it could not be asked.
4. Only then is the vault written (`VaultStore::put`, a new version).

A malformed or rejected key leaves the vault exactly as it was, with no version number used, and the refusal never quotes the value. The shape check is a cheap refusal of the obvious mistake. The provider's answer is the proof.

[Codes and guarantees](secret-collect-codes.md).
