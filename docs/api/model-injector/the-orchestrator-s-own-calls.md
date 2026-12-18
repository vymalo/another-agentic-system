# The orchestrator's own calls

Part of [the model-credential injector](../model-injector.md).

The outbox worker asks for a thread's title, description and suggestions itself, outside any run (`crates/app/src/dispatcher/utility.rs`). These calls do not use the injector or the broker's lease (ADR 0123). The orchestrator holds no model key and sends no bearer.

The worker sends `POST {orchestrator.tasks.baseUrl}/responses` (OpenAI Responses wire) to the model gateway and signs it in process with its own leaf (ADR 0126). It sends the person's signed prompt byte for byte (base64url): the envelope and binding stored with the thread's latest message, in `Prompt-User-Signature` and `Prompt-Binding`.

| The gateway answers | The orchestrator |
|---|---|
| `200` | uses the text |
| `403`, `error.code` `prompt_expired` | skips; the thread keeps its first words |
| `403`, `error.code` `prompt_signature_invalid` | skips and logs one warning, without the value |
| any other refusal | takes the "could not be had now" path |

**No stored envelope, no call.** If the latest message had no signed prompt, the worker logs one debug line (never the envelope) and the thread keeps its first words. A signed fork needs a `messageId` for the same reason: it copies the signed message it names.

Set `model.baseUrl` to the injector's Service for the agents. The chart does not guess the route, and mounts no token for the orchestrator's own calls.
