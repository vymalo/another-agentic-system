# Model relay: 4. The endpoint

Part of [model relay (v1)](../model-relay-v1.md).

- **Routes:** `POST {url}/v1/chat/completions` and `GET {url}/v1/models`, under `/model-relay/{threadId}`. Everything else is `404` `unsupported_endpoint` (no embeddings, completions, Responses API, files or images in v1).
- **A machine route** outside the edge identity (no cookie), like the thread tools, named `model-relay` in `server.surfaces`. The `Host` is checked against `modelRelay.allowedHosts` (default the host of `publicUrl`) after the token. A request with an `Origin` header is `403`: an agent is not a browser.
- **`Authorization: Bearer <token>`**, so an unmodified OpenAI client works with `api_key = token` and `base_url = {url}/v1`.
- **`GET /v1/models`** answers from the token's `mdls` (`{"object": "list", "data": [{"id", "object": "model", "owned_by": "orchestrator"}]}`), never from the upstream.

[The call](call.md), [answers and errors](answers.md), [timeouts](timeouts.md).
