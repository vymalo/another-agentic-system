# Attachments: what is built

Part of [attachments (v1)](../attachments.md).

The transport is built with nothing switched on. The dispatcher puts no file in a request, and the binary gives no adapter a way to sign.

- **The port.** `SendRequest.attachments` is a list of `{key, mediaType, filename?}`, with `key` the store's `threads/<thread>/<sha256>`. It holds no URL.
- **Who signs.** Decision 1 says the dispatcher mints the link when it sends. In the code the agent adapter mints it during the dispatcher's send. The adapter asks a port, `AttachmentLinks`. `PresignedLinks` is that port over the store's `presign_get`, with a lifetime of its own (decision 2). No configuration key sets it yet. A request never holds a URL, and a retry signs again.
- **A2A.** The text part, then one URL part per file with `mediaType` and `filename`, never bytes. A steer is the same. No card is read for it (open item 5).
- **A file is never dropped.** If a link cannot be made, the message is not sent. It is retried when the store failed for now, and refused when it never will sign or the adapter cannot. Files on anything but a text message are refused.
- **An agent hosted in the orchestrator's process refuses** a message with files and asks for no link. Adam would put the link in the model's text, and its journal in Postgres would keep it, against decision 1.
- **Logs.** The adapter logs no link and no file name. A request's `Debug` shows a file's key and media type, and only the length of its name. What an agent says back is not scrubbed.
