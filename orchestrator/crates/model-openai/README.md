# orch-model-openai

`ChatModel` over an OpenAI **Responses**-compatible endpoint: one JSON
`POST {base}/responses` with `stream: false` and `store: false`, and the text of the `message`
output as the answer. It holds **one client configuration per endpoint name**
(`models.endpoints.<name>` of the configuration file) and sends each request to the
endpoint it names.

**No key.** The adapter holds no model key and sends no `Authorization` header (ADR 0123). It signs each call in process with the
orchestrator's own leaf ([`orch-leaf`](../leaf/README.md), ADR 0126). A body of at most 4 KiB goes as a single message. A longer body
goes as a stream with a `Stream-Header`. The signature covers the path without its query, lasts 60 seconds and never outlives the leaf.
The endpoint is the model gateway, not a signing proxy. A process with no valid leaf fails the call as `Unreachable` and **sends
nothing**.

Each call carries the person's signed prompt: the envelope and the binding stored with the message it summarises. They travel in the
headers `Prompt-User-Signature` and `Prompt-Binding`, base64url, byte for byte, both marked sensitive.
A request with no signed prompt is `Rejected` and is **not sent**.

## Where it sits

An **adapter** of the `ChatModel` port in [`orch-ports`](../ports/README.md)
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)). It is the one
protocol every model endpoint speaks (a hosted model, a gateway, a local server), so nothing
here is specific to a vendor: no host SDK, no gateway product
([ADR 0005](../../../docs/architecture/09-architecture-decisions.md),
[ADR 0007](../../../docs/architecture/09-architecture-decisions.md)). Only the binary
([`orchestrator`](../../bin/orchestrator/README.md)) depends on it, and only to build the model
the dispatcher asks for the utility tasks (a thread's title and description,
[ADR 0035](../../../docs/architecture/09-architecture-decisions.md)).

## API at a glance

| Item | What |
|---|---|
| `OpenAiChat::new(impl IntoIterator<Item = (String, OpenAiConfig)>) -> Result<_, BuildError>` | implements `ChatModel` over the endpoints it is given, by name; installs the `rustls` crypto provider if none is installed. **A request names its endpoint** (`ChatRequest.endpoint`); a name the adapter does not hold is `ModelError::NotConfigured` and nothing is sent anywhere (the configuration checks that every task names an endpoint, so that is a bug, never a configuration outcome). No endpoints is a model that holds none. `endpoint_names()` lists them. Cheap to clone (the endpoints, each with its own HTTP client and timeout, are shared) |
| `OpenAiConfig::new(base_url)`, `.with_timeout(Duration)`, `.with_reasoning_effort(Option<&'static str>)` | `base_url` is up to and not including `/responses` (`http://127.0.0.1:8090/openai/v1`; a trailing slash is fine); `timeout` covers connecting and answering together (20 s); `use_system_proxy` is off by default; `reasoning_effort` is `None` by default, and then the body has no `reasoning` member |
| `BuildError` | `BadBaseUrl` (not `http://` or `https://`), `Http` (the TLS backend did not start); each names the endpoint, by its name, never a URL |

The request is `{"model", "instructions", "input", "max_output_tokens", "stream": false, "store": false}`.
It also has `"reasoning": {"effort": ...}` when the endpoint names an effort (`models.endpoints.<name>.reasoningEffort`).
A model that thinks spends the few tokens of a title on its thinking unless the call says `none`.
The text is read from the `output` items of type `message`, in the parts of type `output_text`.
`ChatModel::answer` also reads the `usage` member (`input_tokens`, `output_tokens`, `total_tokens`, `input_tokens_details.cached_tokens`, `output_tokens_details.reasoning_tokens`) into the answer's `tokens`, for the person's usage (ADR 0065, amended 2026-12-12). A `usage` that is missing, has another shape, or has a total that is not the sum gives no tokens. The answer stands, because a count is never made up. `complete` is the same text.

How an answer maps to the port's errors (`Classify`):

| The endpoint | `ModelError` | Class |
|---|---|---|
| 2xx with a `message` output that has text | the text | |
| 2xx that is not a response, has no text, or is over 256 KiB | `Protocol` | transient |
| 429 | `RateLimited` (its `Retry-After` in seconds, at most an hour) | rate limited |
| 403 with `error.code` `prompt_expired` | `PromptExpired` | rejected |
| 403 with `error.code` `prompt_signature_invalid` | `PromptInvalid` | invalid |
| 401, any other 403 | `Unauthenticated` | permanent |
| 408, 5xx, a timeout, a connection that failed | `Unreachable` (no URL in the text) | transient |
| a redirect | `Rejected` ("configure the final URL") | permanent |
| any other 4xx | `Rejected` (the endpoint's own `error.message`, cut at 300 characters, never the request) | permanent |

The envelope and the binding are never part of an error or a log line, and `OpenAiConfig` and `OpenAiChat` print `<redacted>` for the endpoint's address in `Debug` (a deployment may keep it in a secret store, `baseUrl: { file }`: [ADR 0035](../../../docs/architecture/09-architecture-decisions.md)). A redirect is never
followed, so the envelope goes to the configured endpoint and nowhere else. Nothing is retried here:
the caller decides by the error's class.

## Tests

Offline: an in-process `axum` stub of the endpoint, over real HTTP. No environment variables.

* `tests/openai.rs`: the `ChatModel` conformance suite of `orch-ports` (`chat_model_conformance!`).
  It also holds what only this adapter says. The exact request body. Both headers byte for byte, and no `Authorization` header.
  A request with no envelope or binding is not sent. The two 403 codes are told apart from each other and from a plain refusal.
  An answer with no text (several shapes) is a retryable protocol error. The wait asked for is passed on and bounded.
  A refusal's words are cut. A redirect is not followed. A timeout and a port nobody listens on. An answer over the bound is
  not read. A bad base URL is refused when the adapter is built. `Debug` redacts the address. Several endpoints.
* The same file checks the reasoning effort: a named one goes out as `reasoning.effort`, and with none named the body has no such member.
