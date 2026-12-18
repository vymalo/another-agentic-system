# Attachments: the flow

Part of [attachments (v1)](../attachments.md).

```mermaid
sequenceDiagram
  accTitle: Interaction: a named message hands the file to the agent
  participant C as Client
  participant O as Orchestrator (API)
  participant S as Artifact store
  participant L as Event log and outbox
  participant D as Dispatcher
  participant X as Agent adapter
  participant A as Agent
  C->>O: a run: one new message, vymalo.attachments [{sha256}]
  O->>O: writable_thread, then can the store sign a link?
  O->>S: look up threads/{thread}/{sha256}, each hash
  S-->>O: size, media type, name
  O->>L: commit user_message parts (no URL)
  D->>L: take the delivery
  D->>X: send: each file's key, media type and name, no URL
  X->>S: presign_get, the agents' lifetime
  S-->>X: a signed link
  X->>A: the message, one URL part per file
  A->>S: GET the link before it expires (open item 5)
```

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: an attachment, from upload to a named message
  [*] --> Uploaded: 201 from the upload route
  Uploaded --> Named: a message that passes the check is committed
  Uploaded --> Uploaded: a refused message writes nothing
  Named --> Linked: a link is signed while the message is sent
  Linked --> Expired: the link's lifetime ends
  Expired --> Linked: another send signs a new link
  Uploaded --> Erased: the thread is deleted
  Named --> Erased: the thread is deleted
  Linked --> Erased: the thread is deleted
  Expired --> Erased: the thread is deleted
  Erased --> [*]
```
