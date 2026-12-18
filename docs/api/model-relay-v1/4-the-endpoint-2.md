# A2A extension: model relay (v1): 4. The endpoint, part 2

Part 2 of [A2A extension: model relay (v1): 4. The endpoint](4-the-endpoint.md).

1. `model` becomes the upstream name of the resolved model ([section 5](4-the-endpoint-7.md#5-which-model)).
2. For `stream: true` it sets `stream_options.include_usage` to `true` (other `stream_options` are kept), so the last chunk carries the usage it must record.

Every other member passes untouched: `messages`, `tools`, `tool_choice`, `parallel_tool_calls`, `response_format`, `max_tokens` and `max_completion_tokens`, `temperature`, the provider's reasoning settings, and any
member this page does not know. **Tool calls and reasoning fields pass through both ways and are never read, rewritten, filtered or logged:** `tool_calls` and the `tool` role in a request, `tool_calls`,
`reasoning_content` or `reasoning` (the name varies by provider, *unverified*) in a response or a delta. The relay executes no tool: a tool call goes back to the agent. No person's identifier is added to the request.

Next: [part 3](4-the-endpoint-3.md).
