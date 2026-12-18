# Thread tools: the card

Part of [thread tools (v1)](../thread-tools-v1.md).

**The card:** `{"capabilities": {"extensions": [{"uri": "https://agents.vymalo.com/a2a/extensions/thread-tools/v1", "required": false}]}}`.

- The orchestrator reads it on every send, never caches it and fails closed. An unreadable card, or one without the URI, gives no grant.
- The extensions a live card lists are read into one closed set (thread tools, UI catalog, steps, mentions). The AG-UI capabilities document shows them under `custom` ([`agui.md`](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)).
