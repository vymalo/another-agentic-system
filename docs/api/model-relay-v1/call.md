# Model relay: the call

Part of [4. The endpoint](endpoint.md).

The body is a JSON object of at most `modelRelay.maxRequestBytes` (8 MiB, else `413` `request_too_large`). The relay changes two things and nothing else:

1. `model` becomes the upstream name of the resolved model ([which model](which-model.md)).
2. For `stream: true` it sets `stream_options.include_usage` to `true` (other `stream_options` kept), so the last chunk carries the usage to record.

Everything else passes untouched: `messages`, `tools`, `tool_choice`, `parallel_tool_calls`, `response_format`, `max_tokens`, `max_completion_tokens`, `temperature`, reasoning settings and any unknown member. Tool calls and reasoning fields pass both ways and are never read, rewritten, filtered or logged: `tool_calls` and the `tool` role in a request; `tool_calls`, `reasoning_content` or `reasoning` (the name varies, unverified) in a response or delta. The relay executes no tool; a tool call goes back to the agent. No person's identifier is added.

The upstream request is `POST {baseUrl}/chat/completions` of the model's named endpoint ([ADR 0035](../../architecture/09-architecture-decisions.md)), with the orchestrator's key, `Content-Type: application/json`, the client's `Accept` and no other client header. No redirect is followed.
