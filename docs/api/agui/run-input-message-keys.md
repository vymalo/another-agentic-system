# AG-UI run input keys: the message

Part of the [AG-UI binding](../agui.md). Keys of `forwardedProps`, each checked before any write.

| Key | On | Effect and where it shows |
|---|---|---|
| `vymalo.mentions` | a message | 400, 422 or 503 before any write; `user_message.mentions`; `metadata["vymalo.mentions"]` on `TEXT_MESSAGE_START` ([`mentions-v1.md`](../mentions-v1.md)). |
| `vymalo.parts` | a message | Data and uploaded file ids. `422 parts_unavailable` when `chat.parts` is `false` (on by default). Shown in `metadata["vymalo.parts"]` ([`message-parts-v1.md`](../message-parts-v1.md)). |
| `vymalo.tier` | a message | Shown in `metadata["vymalo.tier"]`; capabilities carry `{tiers, default, maxTier?}` ([`access-tier-v1.md`](../access-tier-v1.md)). |
| `vymalo.locale` | a message | A BCP 47 tag, 400 if bad. A hint, logged on the `user_message` ([`locale-v1.md`](../locale-v1.md)). |
| `vymalo.model`, `vymalo.reasoningEffort` | a message | Checked against the live card: 422 `model_not_offered` or `reasoning_not_offered` with `offered`. Not a hint ([`model-pick-v1.md`](../model-pick-v1.md), [how](locale/locale-3.md#model-pick)). |

A command has no key: it is the message's text, `/name <arguments>` ([`commands-v1.md`](../commands-v1.md)).
