# A2A adapter

- **Protocol.** A2A 1.0 only (the pinned `a2a-*-lf` crates do not speak 0.3): `SendStreamingMessage`, `SubscribeToTask` (the port's `resubscribe`), `GetTask`, `CancelTask`, `ListTasks`.
- **Live cards.** Every operation reads the agent card fresh; nothing about releases is cached (ADR 0008). `releases` is offered only when the card declares the release-channels extension with well-formed parameters. A selected release is refused, never run as the default, when the live card no longer offers it.
- **Errors.** The card request keeps its HTTP status:
  - 401 and 403: `Unauthenticated`. 429: `RateLimited` with its `Retry-After`, capped at an hour. 408 and 5xx: `Unreachable`. Other 4xx: `Rejected`.
  - The SDK drops the status of a JSON-RPC call, so those failures are classified by JSON-RPC code and SDK message prefix. Connection failures are retryable `Unreachable`. An answer that is not JSON-RPC (a proxy's 401 page) is a bounded retryable `Protocol`. Invalid requests and missing extensions are permanent `Rejected`.
  - The transport error stays as the error's `source` and never reaches the chat.
- **Limits.**
  - `SubscribeToTask` works only for tasks running in the answering process, hence the dispatcher's `GetTask` polling fallback.
  - `Task.history` is not replayed.
  - An artifact not marked `lastChunk` is emitted when the agent's next event arrives.
  - `find_task_by_message` finds only messages the agent records in the task history.
