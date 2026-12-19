# API at a glance

| Item | What |
|---|---|
| `OpenAiChat::new(impl IntoIterator<Item = (String, OpenAiConfig)>) -> Result<_, BuildError>` | implements `ChatModel` over the endpoints given, by name; installs the `rustls` crypto provider if none. A request names its endpoint (`ChatRequest.endpoint`); a name not held is `ModelError::NotConfigured` and nothing is sent (the configuration checks every task names an endpoint, so that is a bug). `endpoint_names()` lists them. Cheap to clone |
| `OpenAiConfig::new(base_url)`, `.with_timeout`, `.with_reasoning_effort(Option<&'static str>)` | `base_url` is up to, not including, `/responses` (`http://127.0.0.1:8090/openai/v1`; a trailing slash is fine). `timeout` covers connecting and answering together (20 s). `use_system_proxy` is off. `reasoning_effort` is `None`: the body then has no `reasoning` member |
| `BuildError` | `BadBaseUrl` (not `http(s)://`), `Http` (the TLS backend did not start); each names the endpoint, never a URL |

The request: [request and usage](request.md).

`ChatModel::transcribe(&TranscribeRequest)` asks the same endpoint for the words of a recording and returns the answer's `text`. It sends one signed `POST {base}/audio/transcriptions` with a `multipart/form-data` body: `model`, `response_format=json` and the WAV as `file`. It carries the person's envelope and binding and maps every status as a question does. It is billed by the gateway for each call, and nothing here retries.
