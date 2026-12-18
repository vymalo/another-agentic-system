# Prompt statement (v1): security

Part of [A2A extension: prompt statement (v1)](../prompt-statement-v1.md).

- The orchestrator holds no signing key for this extension.
- The envelope and binding are in no log line, frame, event or export: `Debug` shows only a length.
- A signed prompt is reusable inside its run until the gateway's age limit. The orchestrator adds no replay claim, so a compromised agent can reuse it inside its thread until it expires.
- The URI is gated on the live card per call: an agent that stops listing it stops receiving the envelope at once.
