# Signed requests: keys and rotation

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

- The orchestrator holds one Ed25519 private key per tool server entry. A key is for one server. It sits in the configuration by reference (`{ env }` or `{ file }`, a PKCS#8 PEM; [`config.md`](../config/toolservers/every-key-continued.md#toolservers)), never in the file.
- The tool server pins up to two public keys at a time, so a key changes with no moment of failed requests. In this order, each step safe where it stands:
  1. The server also pins the new public key K2 (nothing is signed with it yet). The orchestrator still signs with K1.
  2. The orchestrator's configuration names K2 and the pods roll. Objects signed with K1 still in flight verify, because both are pinned.
  3. Once no pod signs with K1, the server unpins it.
- Change a key on a schedule, and at once if it may have leaked. [When the orchestrator cannot sign](cannot-sign.md).
- A `kid` is eight bytes, so two keys can share one in theory (about 2^32 keys for a collision). A receiver tries every pinned key whose `kid` matches; `open_claims` does it.
