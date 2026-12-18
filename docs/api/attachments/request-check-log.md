# Attachments: the request, the check and the log

Part of [attachments (v1)](../attachments.md).

## The request

The run that carries the message names the files in `forwardedProps`, as other message members do ([`agui.md`](../agui/words/reasoning.md)):

```json
{"vymalo.attachments": [{"sha256": "<64 lower-case hex digits>"}]}
```

At most 10 distinct entries (a starting limit). A client names a file by its hash only. The server takes the size, type and name from the store and ignores any a client sends.

[The check](the-check.md).
