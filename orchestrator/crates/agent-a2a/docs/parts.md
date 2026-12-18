# Data parts and file ids (ADR 0128)

A message carries the `data` parts and `files` of a `SendRequest`, and so does a steer. A file goes as one data part of `application/vnd.vymalo.file-ref+json`, `{fileId, mediaType, size, filename?}`: the id, never a link or bytes. The order is the text, the files, then the data. The adapter reads no file.

The live card decides for every message (ADR 0008):

- each part's type must be in `defaultInputModes` (the type, `type/*` or `*/*`), and a file needs the card to list `file-refs/v1` too;
- otherwise the adapter refuses the whole message with `AgentError::Unsupported` and sends nothing. A message that is not text is refused the same way;
- the rules are the same on the compact wire: the parts ride in the input's `message.parts`, which `a2a.cstack` carries as A2A JSON.

The check is `orch_ports::parts_refusal`, shared with the embedded engine's client and the application's intake. `FILE_REF_MEDIA_TYPE` names the type. Logs carry counts only. Contract: `docs/api/file-refs-v1.md`.

One part needs no input mode: the answer to a question set (`application/vnd.vymalo.questions-answer+json`). A card listing `questions/v1` takes it ([`2-answers-and-helpers.md`](../../../../docs/api/questions-v1/2-answers-and-helpers.md)); a card that does not is refused it.

Tests: `tests/parts.rs` against the in-process fake agent (`FakeAgentOptions::input_modes` sets the card's modes); `tests/compact_wire.rs` sends the answer on the compact wire.
