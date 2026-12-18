# A2A extension: model relay (v1): 4. The endpoint

This page is part of [A2A extension: model relay (v1)](../model-relay-v1.md).

## 4. The endpoint

- **Routes:** `POST {url}/v1/chat/completions` and `GET {url}/v1/models`, under `/model-relay/{threadId}`. Everything else is `404` `unsupported_endpoint` (embeddings, completions, the Responses API, files, images: not in v1).
- **A machine route,** outside the edge identity (no cookie), like the thread tools. The `Host` is checked against `modelRelay.allowedHosts` (default the host of `publicUrl`) after the token; a request with an `Origin`
  header is refused with 403 (an agent is not a browser). The surface is named `model-relay` in `server.surfaces`.
- **`Authorization: Bearer <token>`**, so an unmodified OpenAI client works with `api_key = token` and `base_url = {url}/v1`.
- **`GET /v1/models`** answers from the token's `mdls` (the OpenAI list shape: `{"object": "list", "data": [{"id", "object": "model", "owned_by": "orchestrator"}]}`), never from the upstream.

### The call

The body is a JSON object of at most `modelRelay.maxRequestBytes` (8 MiB, else `413` `request_too_large`). The relay **changes two things and nothing else**:

Next: [part 2](4-the-endpoint-2.md).
