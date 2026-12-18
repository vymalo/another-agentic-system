# Signed requests to a tool server (v1): Time: Keys and rotation

Part 6 of [Signed requests to a tool server (v1): Time](time.md).

## Keys and rotation

- The orchestrator holds **one Ed25519 private key per tool server entry**, in its configuration **by reference** (`{ env }` or
  `{ file }`, a PKCS#8 PEM; [`config.md`](../config/toolservers.md#toolservers)), never in the file. A key is for **one** server: the
  server that pins its public half is the only one that can be told apart from another by it.
- The tool server pins **up to two** public keys at a time, so a key can change without a moment in which requests fail:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: keys and rotation
  [*] --> OneKey: the server pins K1, the orchestrator signs with K1
  OneKey --> BothPinned: the server also pins K2 (K1 still signs)
  BothPinned --> Switched: the orchestrator's configuration names K2 and the pods roll
  Switched --> OneKey2: the server unpins K1 once no pod signs with it
  OneKey2 --> [*]: the server pins K2, the orchestrator signs with K2
```

Next: [part 7](time-7.md).
