# Parts of a message

A user message that has parts shows them in `metadata["vymalo.parts"]` of its `TEXT_MESSAGE_START` (`PARTS_KEY`). A data part is shown as sent. A file is `{kind, fileId, size, mediaType, filename?}`, `fileId` being `file-<thread>-<sha256>`. A message with none has no member. A reader of a shared thread gets an event without parts.

`CardFacts` gains `input_modes` (`Some` only for a card listing `file-refs/v1`) and `parts` (the deployment takes them); a literal needs both. The capabilities document then has `custom["vymalo.inputModes"]` and `custom["vymalo.partLimits"]` (`INPUT_MODES_KEY`, `PART_LIMITS_KEY`; the limits are the core's constants). Tests: `tests/projection.rs`, `tests/capabilities.rs`.
