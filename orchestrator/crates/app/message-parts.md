# orch-app: the parts of a message (ADR 0128)

`App::submit` (an `Input::UserMessage` with `parts`) and `create_thread_as` (`Inbound.parts`, a new field: use `..Inbound::default()`) take a message's data and file parts. Nothing is written until two checks pass: the limits of `check_parts` (16 parts, 10 files, 10 MiB a file, 100 MiB a message), then a lookup of each file under the sender's own account and the message's thread (`check_message_parts`).

- A file of another account, of another thread, or that never existed gives one `AppError::Unprocessable` with one text: the answer says nothing of what exists. A file that is the sender's but not the size or type the message says is `AppError::Invalid`. With no store a file is refused (`AppError::Attachment`) and data still passes.
- The key is built from `UserId::as_str()` (trimmed, lower-cased), as the file routes build it.

Surfaces and dispatch: [surfaces](message-parts-surfaces.md).
