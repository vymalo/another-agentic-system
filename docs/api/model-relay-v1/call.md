# Model relay: the call

Part of [4. The endpoint](endpoint.md).

The body is a JSON object of at most `modelRelay.maxRequestBytes` (8 MiB, else `413` `request_too_large`). The relay changes two things and nothing else:

1. `model` becomes the upstream name of the resolved model ([which model](which-model.md)).
2. For `stream: true` it sets `stream_options.include_usage` to `true` (other `stream_options` kept), so the last chunk carries the usage to record.

Everything else passes untouched: `messages`, `tools`, `tool_choice`, `parallel_tool_calls`, `response_format`, `max_tokens`, `max_completion_tokens`, `temperature`, reasoning settings and any unknown member. Tool calls and reasoning fields pass both ways and are never read, rewritten, filtered or logged: `tool_calls` and the `tool` role in a request. `tool_calls`, `reasoning_content` or `reasoning` (the name varies, unverified) in a response or delta. The relay executes no tool; a tool call goes back to the agent. No person's identifier is added to the body.

**Refused as `400`:** a call with a member that lets a gateway pick another model, address or credential. The deployment chooses all three. Examples are `models`, `fallbacks`, `provider`, `base_url`, `api_key`, `extra_headers` and `extra_body`; the list is `REFUSED` in `crates/surface-model-relay/src/call.rs`, compared without case. So are two things the endpoint would run itself: `web_search_options`, and a tool whose `type` is not `function` or `custom`.

The top-level members are sent in name order. A member written twice is sent once, with its last value: two readers of one body could otherwise read two different models.

The upstream request is `POST {baseUrl}/chat/completions` of the model's named endpoint ([ADR 0035](../../architecture/09-architecture-decisions.md)), signed in process with the orchestrator's own leaf ([ADR 0126](../../architecture/09-architecture-decisions.md)). It carries `Content-Type: application/json`, an `Accept` the relay sets, the person's signed prompt and no client header. No redirect is followed.
