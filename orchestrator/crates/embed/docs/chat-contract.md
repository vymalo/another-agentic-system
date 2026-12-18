# The chat contract

The contract is in [`docs/api/agui.md`](../../../../docs/api/agui.md), "Chat contract of an application client". `tests/chat_contract.rs` proves each piece; `tests/chat_kit.rs` runs it through `orch-chat-kit`'s `chat_conformance!`.

- `stream_agui_from`: replay after a seq.
- `post_message_with_id`: with a client message id, a retry is one message.
- `EmbedPorts::admission`: an `Admission` that answers `Limit` (the 402) as one `CUSTOM` event `vymalo.limit_reached`.
- `EmbedPorts::min_client_version` with `with_client_version`: the 426 gate. `ClientVersion` lives in `orch-core`; `orch-api` re-exports it.
