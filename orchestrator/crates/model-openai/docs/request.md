# The request and usage

The request is `{"model", "instructions", "input", "max_output_tokens", "stream": false, "store": false}`, plus `"reasoning": {"effort": ...}` when the endpoint names an effort (`models.endpoints.<name>.reasoningEffort`). A model that thinks spends a title's few tokens thinking unless the call says `none`. The text is read from `output` items of type `message`, parts of type `output_text`.

`ChatModel::answer` also reads `usage` (`input_tokens`, `output_tokens`, `total_tokens`, `input_tokens_details.cached_tokens`, `output_tokens_details.reasoning_tokens`) into the answer's `tokens` (ADR 0065). A `usage` that is missing, shaped otherwise or whose total is not the sum gives no tokens. The answer stands, since a count is never made up. `complete` is the same text.
