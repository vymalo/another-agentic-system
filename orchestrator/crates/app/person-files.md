# orch-app: a person's files

The files a person attaches to their messages (ADR 0128, amended). The crate's [README](README.md) has the rest of the crate.

`App::store_person_file`, `read_person_file`, `delete_person_file` and `delete_person_files` serve `/api/files/...` (ADR 0128,
amended) over the `PersonFiles` port. Each builds the key from the caller's own account. So another person's id reads as not
found.

An upload needs `thread.write`. The thread is the caller's, or one the orchestrator does not hold (a device's). The body must be
within `attachment_limit()` (10 MiB at most), checked before the put. The type is read from the bytes by `person_file_type`.
A declared type is a hint.

`my_files`, `delete_my_file` and `replace_my_file` (`src/app/my_files.rs`) serve `/api/me/files`: every file of the account, whatever the chat. What replaced what is in the meta of the newer object (`ArtifactMeta::replaces`), as the hash the log names. Contract: [all files](../../../docs/api/files/all-files.md). Tests: `tests/my_files.rs`.

Other code reaches the files too:

- A thread delete (`erase_and_purge`) removes the owner's files of each deleted thread.
- `erase_person_files(owner)` removes every file of one account. The account erase calls it once its rows are gone.
- The tools of a chat's agent list and open the files through `App::chat_files` and `App::read_chat_file` (`src/app/chat_files.rs`): what the people sent and what the agents handed over, each read at the keys of that thread and its owner. They check no person: the caller already holds the thread's record. Tests: `tests/chat_files.rs`.
- A fork copies, for the person who forks, each file its copied messages name (`copy_person_files_to_fork`), or its newer version.
- The next message after a replacement tells the chat's agent and brings the newer version (`src/dispatcher/newer.rs`).

## A voice note, for the agent

When a message that names a file of type `audio/ogg` goes to the agent, `Dispatcher` decodes the note to 16 kHz mono WAV. The decoder is `src/voice`: its own Ogg page reader, `opus-decoder` for Opus and `lewton` for Vorbis, both pure Rust. It stops at `tasks.transcription.maxSeconds`. `Dispatcher` then asks the model gateway for the words through `ChatModel::transcribe` and puts them after the person's text in a `<voice-note source="dictation">` block. The file part is sent as before. It is a cause (the send) and never a timer; it is on by default, billed for each call and never retried. Over the byte or time cap, with no signed prompt or on any failure, the agent gets the file alone. A line tells it the note could not be transcribed. The run never fails for it. The settings are `AppConfig::transcription`. Tests: `tests/voice_notes.rs` (against the scripted model, with an Opus and a Vorbis fixture in `tests/fixtures/`) and the `voice` unit tests.
