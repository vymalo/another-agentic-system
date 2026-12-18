# Wire: the lifecycle of a first-party request

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

```mermaid
stateDiagram-v2
  accTitle: The lifecycle of a first-party request, from received to answered or refused
  [*] --> Received
  Received --> Verifying: compact signed wire
  Received --> Decoding: plain CBOR, or JSON from a third party
  Verifying --> Refused401: bad signature, unknown key, replay
  Verifying --> Refused413: over the route's limit
  Verifying --> Busy503: the replica's body budget is full
  Verifying --> Decoding: every chunk verified
  Decoding --> Refused400: malformed CBOR, too deep, trailing item
  Decoding --> Refused415: JSON on a first-party credential, from phase 7
  Decoding --> Handled
  Handled --> Answered: CBOR, a CBOR sequence or the answer form, as Accept asks
  Answered --> [*]
```
