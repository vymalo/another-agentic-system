# Wire: the life of a file key

Part of [the wire (v1)](../wire-v1.md). Nothing here is built yet ([ADR 0130](../../architecture/09-architecture-decisions.md)).

```mermaid
stateDiagram-v2
  accTitle: The lifecycle of a file key, from stored to fetched or expired
  [*] --> Stored
  Stored --> KeySent: the event carries the key
  KeySent --> UrlAsked: the client wants the bytes
  UrlAsked --> NotFound: not the caller's thread
  UrlAsked --> Downloaded: the store cannot presign, the route streams the bytes
  UrlAsked --> UrlIssued: presigned GET
  UrlIssued --> Fetched: GET before the expiry
  UrlIssued --> Expired: the expiry passed, ask again
  Expired --> UrlAsked
```
