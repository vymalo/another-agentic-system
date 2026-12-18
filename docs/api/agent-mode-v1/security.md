# Agent mode: security

Part of [A2A extension: agent mode (v1)](../agent-mode-v1.md).

## Security

A mode only narrows what the agent does. The tier caps every mode. adam refuses a mode file's `permission:` at load and narrows by `tools:` alone. So the pick cannot widen anything. Only the name is stored and sent. The name is checked (shape on the way in, the live card for the `422`), so a made-up name writes nothing and reaches nobody.
