# A2A extension: thread tools (v1): secret_collect, part 3

Part 3 of [A2A extension: thread tools (v1): secret_collect](secret-collect.md).

**The order, and what a refusal leaves behind.** The arguments are read; the name must be a vault name and the
provider one of the three (`invalid`); the **shape** of the value is checked against that provider, in one place
(`orch_ports::check_format`: the prefixes and length the provider issues, no white space, at most 4096 bytes) and a
value that is not shaped like a key of it is `key_malformed`; the provider is then asked **once**, with the key, by the
`KeyProver` port (`key_rejected` when the provider answers that the key is not its own; `unavailable` when it could not
be asked); and **only then** is the vault written (`VaultStore::put`, a new version of the name). A malformed key and a
key the provider rejects both leave the vault exactly as it was — no version is written and no version number is used
up — and both refuse with a sentence that **never quotes the value**. The shape check is a cheap refusal of the obvious
mistake, not a proof: the provider's answer is the proof, and a key that passes the shape is only a candidate until it
answers.

Next: [part 4](secret-collect-4.md).
