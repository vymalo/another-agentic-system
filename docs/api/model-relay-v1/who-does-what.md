# Model relay: who does what

Part of [model relay (v1)](../model-relay-v1.md).

| Part | Does |
|---|---|
| **Agent** | Lists the extension. When a message activated it: sends model calls to `{url}/v1/chat/completions` with the token as API key, takes the model list from `/v1/models`, and does not report those calls again through [`usage/v1`](../usage-v1.md) (the orchestrator cannot match them, so both would count twice). A report whose task starts with `relay:` is dropped. |
| **Orchestrator** | Activates only when the live card lists it and a relay is configured. Mints the token, serves the two routes, resolves the model, checks the budget, signs the call with its own leaf and forwards it, passes the stream through, records one `model_usage` per call. Never logs a prompt or an answer. |
| **Model server** | Any OpenAI-compatible endpoint named in `models.endpoints` ([`config.md`](../config.md)). Knows nothing of threads. It learns the person only from their signed prompt. |
| **Web** | Shows a model chip in the composer, only for an agent whose card lists the extension. Sends the person's pick with each message. |
