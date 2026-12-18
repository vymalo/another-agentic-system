# orch-app: surfaces and dispatch of parts

`parts::parse` reads `forwardedProps["vymalo.parts"]` into `PartRequest`s (`THREAD_PARTS_KEY`): a data part, or a file by its id, nothing else (`AppError::Invalid` otherwise). `App::message_parts(who, thread, &[PartRequest])` makes `MessagePart`s: data stays; a file is read from the sender's own file of that id, its size, type and name from the store, never the request.

- `AttachmentRefusal::PartsOff` (`parts_unavailable`, `Unsupported`, `422`) is the answer while `chat.parts` is off.
- `list_agents` gives `AgentInfo.input_modes` only for a card listing `file-refs/v1`.
- `reader_event` leaves parts out of a message a reader of a shared thread sees.

## Dispatch

The dispatcher turns a delegation's or steer's parts into `SendRequest.data` and `.files` (`SendFile.file_id` is `file-<thread>-<sha256>`), in order, none dropped. `Input::Redeliver` carries them.

A purge row holds a thread and no account, so the purge sweep cannot retry the person's files of a thread whose inline purge failed. Tests: `tests/message_parts.rs`, `tests/person_files.rs`, `src/reader.rs`.
