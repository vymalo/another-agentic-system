# The four cases and the macro

| Case | What it proves |
|---|---|
| `replay_from_a_seq_says_only_what_follows` | a replay from a sequence starts with `RUN_STARTED`, ends with `RUN_FINISHED`, and holds exactly the thread's resume points after the cursor (no gap, no repeat) |
| `a_client_message_id_makes_a_retry_one_message` | the same `messageId` sent twice is one message in the log |
| `a_limit_is_one_custom_event` | a 402 is one `CUSTOM` named `vymalo.limit_reached` with `{status: 402, code, message}`; a home reporting `NotApplicable(reason)` skips it |
| `an_old_or_unstated_client_is_refused` | a client below the minimum, an unreadable one or none is `UpdateRequired`; one at the minimum sends |

Each case takes a factory `Fn(Setup) -> impl Future<Output = Option<H>>` (an `async fn` is one) that builds a fresh, isolated home. `None` means the home is unavailable: the case prints `skipped: …` and passes, as the port testkits do.

```rust
use orch_chat_kit::{Setup, chat_conformance};

async fn make(setup: Setup) -> Option<MyHome> { /* ... */ }

chat_conformance!(make);
```

`chat_conformance!` writes one `#[tokio::test]` per case, named after it. The consumer needs `tokio` with `macros` and `rt` as a dev-dependency.
