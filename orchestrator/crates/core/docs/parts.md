# Message parts and input modes (ADR 0128)

- `AgentInfo.input_modes` is `Some(types)` only when the live card lists `file-refs/v1` (`inputModes` on the wire). `KnownExtension::FileRefs` (`FILE_REFS_EXTENSION`): a card that lists it takes a person's files by id. `KnownExtension::ALL` holds ten.
- `MessagePart` is a closed enum, `kind`-tagged, camelCase: `Data { media_type, data }` and `File { sha256, size, media_type, filename? }`.
- `check_parts(&[MessagePart])` is pure and holds the owner's limits:

| Limit | Value |
|---|---|
| `MAX_PARTS` | 16 |
| `MAX_FILE_PARTS` | 10 |
| `MAX_DATA_PART_BYTES` | 8 KiB (16 KiB for a question's answer) |
| `MAX_DATA_BYTES` | 32 KiB |
| `MAX_FILE_BYTES` (an image too) | 10 MiB |
| `MAX_FILES_BYTES` | 100 MiB |

- A refusal is a closed `PartsRefusal`, every variant `ErrorClass::Invalid`. The core reads no store: the application checks that a file exists and its bytes match.
- An empty `UserMessageData.parts` is left out of the log.
- `Input::UserMessage`, `Command::Delegate`, `Command::Steer` and `Input::Redeliver` take `parts`, so a redelivery keeps them. A rework, a Stop & send and an edit carry none.
- Parts sent while a stop is pending: `TransitionError::PartsWhileStopping` (`Rejected`).
- `file_refs` also returns `user_message` files, so a fork copies them. The text stays the person's words only.
