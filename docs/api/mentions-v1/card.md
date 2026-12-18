# Mentions: the card

Part of [A2A extension: mentions (v1)](../mentions-v1.md).

## 1. The card

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/mentions/v1",
 "required": false}
```

No `params`. The card is read on every send, never cached, and fails closed. The extension is used when the URI matches exactly (no other version, trailing slash or case). The AG-UI capabilities list the URI under `custom`, so the composer can warn before sending ([capabilities](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).
