# Commands: activation

Part of [A2A extension: commands (v1)](../commands-v1.md).

## 2. Activation

The URI goes in the `A2A-Extensions` header and, on a message, in `message.extensions`. **The text form needs no activation**: a message that begins with `/<name>` for a served name is the invocation either way, because the text is the person's own. That is why the orchestrator activates nothing. Activation buys only the [metadata form](metadata-form.md): without it `metadata[<uri>]` is ignored.
