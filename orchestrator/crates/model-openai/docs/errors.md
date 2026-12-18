# Errors

How an answer maps to the port's errors (`Classify`):

| The endpoint | `ModelError` | Class |
|---|---|---|
| 2xx with a `message` output that has text | the text | |
| 2xx that is not a response, has no text, or is over 256 KiB | `Protocol` | transient |
| 429 | `RateLimited` (its `Retry-After` in seconds, at most an hour) | rate limited |
| 403 with `error.code` `prompt_expired` | `PromptExpired` | rejected |
| 403 with `error.code` `prompt_signature_invalid` | `PromptInvalid` | invalid |
| 401, any other 403 | `Unauthenticated` | permanent |
| 408, 5xx, a timeout, a failed connection | `Unreachable` (no URL in the text) | transient |
| a redirect | `Rejected` ("configure the final URL") | permanent |
| any other 4xx | `Rejected` (the endpoint's `error.message`, cut at 300 characters, never the request) | permanent |

The envelope and binding are never in an error or log line. `OpenAiConfig` and `OpenAiChat` print `<redacted>` for the endpoint address in `Debug` (a deployment may keep it in a secret store, `baseUrl: { file }`: [ADR 0035](../../../../docs/architecture/09-architecture-decisions.md)). A redirect is never followed, so the envelope goes to the configured endpoint only. Nothing is retried here: the caller decides by class.
