# Thread tools: the order of `secret_collect`

Part of [`secret_collect`](secret-collect.md).

**Order.** The arguments are read; the name must be a vault name and the provider one of the three (`invalid`). The value's shape is checked against that provider in one place (`orch_ports::check_format`: the provider's prefixes and length, no white space, at most 4096 bytes), else `key_malformed`. The provider is then asked once, with the key, by the `KeyProver` port (`key_rejected` when it says the key is not its own, `unavailable` when it could not be asked). Only then is the vault written (`VaultStore::put`, a new version). A malformed or rejected key leaves the vault exactly as it was, no version number used, and the refusal never quotes the value. The shape check is a cheap refusal of the obvious mistake; the provider's answer is the proof.

[Codes and guarantees](secret-collect-codes.md).
