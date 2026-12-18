# Chat contract of an application client

What an application that embeds the orchestrator (`orch-embed`) or reaches it through a cloud adapter relies on, the same on both. The HTTP binding has each piece.

| Piece | Contract |
|---|---|
| **Replay from a seq** | A client asks for what follows its last `id:` ([connect](../connect/stream.md)). Events up to that `seq` are folded, not said; the stream starts with the open run's opening frames, then the frames after. Embedded: `stream_agui_from(thread, after)` |
| **Client message id** | The application names a message (`messageId`). Sending it again under the same id is the same message, held once; a retry is not new work and uncounted. Embedded: `post_message_with_id` |
| **Limit reached (402)** | The application may refuse new work because the person used what they may, with one `CUSTOM` event `vymalo.limit_reached`, value `{status: 402, code, message}` (`code` stable and machine-readable, `message` for the person),. Embedded: `EmbedError::LimitReached(Limit)`, `Limit::event()`; the rule is an application-supplied `Admission` (none: nothing refused) |
| **Update required (426)** | With `EmbedPorts::min_client_version` set, an operation by a client that states a lower, an unreadable or no version is refused with the [client-version](../../client-version.md) problem (`code: client_update_required`, `minClientVersion`). Embedded: `EmbedError::ClientUpdateRequired { min }`, `with_client_version`. No minimum: none refused |

`orch-chat-kit` (`chat_conformance!`) runs these four cases against an HTTP home and the embed home.
