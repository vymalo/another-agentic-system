# orch-chat-kit

The chat contract of an application client ([`docs/api/agui.md`](../../../docs/api/agui.md), "Chat contract of an application client") as an executable conformance kit: one trait over a chat home, four cases, and a macro that writes one test per case.

`publish = false`. The kit names no transport or adapter: a consuming crate implements `ChatHome` for its own home and runs `chat_conformance!`. The two reference implementations are [`orch-embed`](../embed/README.md) (in process, SQLite) and the HTTP home over [`orch-surface-agui`](../surface-agui/README.md) and [`orch-api`](../api/README.md), each in a `tests/chat_kit.rs`.

```rust
pub trait ChatHome {
    fn limit_rule(&self) -> LimitRule;
    async fn send(&self, thread: Option<&str>, message_id: &str, text: &str) -> Result<Sent, HomeError>;
    async fn replay(&self, thread: &str, after: i64) -> Result<Vec<Frame>, HomeError>;
    async fn user_messages(&self, thread: &str) -> Result<Vec<UserMessage>, HomeError>;
}
```

- `send`: `None` mints a thread, `Some` continues it. `message_id` is the client's own id (the AG-UI `messageId`), a retry's idempotency key. The frames are the run's stream read to its end, each with the sequence it resumes from.
- `replay`: the frames after the log sequence `after` (0 is the start). `user_messages`: the thread's, oldest first.
- `limit_rule`: `Enforced`, or `NotApplicable(reason)`.

The trait is generic, never `dyn`; implementations use native `async fn`.

- [The four cases and the macro](docs/cases.md)
- [Limits, broken homes, consuming](docs/use.md)
