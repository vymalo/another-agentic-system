# Tests

Offline: an in-process `axum` stub of the endpoint, over real HTTP.

**`tests/openai.rs`** runs the `ChatModel` conformance suite of `orch-ports` (`chat_model_conformance!`) and what only this adapter says:

- the exact request body; both headers byte for byte, no `Authorization`;
- a request with no envelope or binding is not sent;
- the two 403 codes are told apart from each other and from a plain refusal;
- an answer with no text (several shapes) is a retryable protocol error;
- the wait asked for is passed on and bounded; a refusal's words are cut; a redirect is not followed; a timeout; a port nobody listens on; an answer over the bound is not read;
- a bad base URL is refused at build; `Debug` redacts the address; several endpoints;
- the reasoning effort: a named one goes out as `reasoning.effort`; with none named the body has no such member.
