# Parts, files, the model pick and live words

## Parts and files (ADR 0128)

A message can carry data parts and files. The application supplies where files live in `EmbedPorts::files`; on a device, `orch-artifacts-fs`'s `FsPersonFiles`. For its own adapter, `orch-ports` has `MemoryPersonFiles` and `person_files_conformance!`.

```rust
let thread = embed.new_thread_id();
let file = embed.store_file(thread, Some("note.txt"), None, &bytes).await?;
embed.create_thread_with_parts(thread, &agent, "read this", vec![file_part(&file)]).await?;
```

| Item | What |
|---|---|
| `new_thread_id()` | a thread id, to keep a first message's files under before the thread exists |
| `store_file(thread, filename, media_type, bytes)`, `read_file`, `delete_file(thread, sha256)` | a person's own files; `file_part(&PersonFile)` names one |
| `create_thread_with_parts`, `post_message_with_parts`, `post_message_with_id_and_parts` | the same calls with typed parts |

The store keeps a file under its thread's id, so take the id first, store, then send. `App` checks the parts before writing: limits, and that each file is the person's own for this thread (another thread's file and a nonexistent one give the same `AppError::Unprocessable`). With no file store (`NoPersonFiles`) `App` refuses a file (`AppError::Attachment`) and takes data parts. Tests: `tests/parts.rs`.

Next: [The model pick (ADR 0086)](pick.md).
