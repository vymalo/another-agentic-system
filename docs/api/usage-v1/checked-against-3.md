# Usage: checked against, part 3

Part 3 of [Usage: checked against](checked-against.md).

**Reported** by the adam-rs builder (2026-10-09, merged `09291a6`, not checked here): the SDK hands metadata numbers back as whole doubles on JSON-RPC and REST. Adam keeps totals on the task only. It writes them on `completed`, `failed`, `canceled`, `input-required` and `auth-required`.

**Not checked:** which OpenAI-compatible gateways send `prompt_tokens_details.cached_tokens` and `completion_tokens_details.reasoning_tokens`. An agent that does not get them leaves the parts out.
