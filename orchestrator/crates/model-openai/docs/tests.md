# Tests

Tests run offline against an in-process `axum` stub of the endpoint, over real HTTP.

`tests/openai.rs` runs the `ChatModel` conformance suite of `orch-ports` (`chat_model_conformance!`). It also checks what only this adapter says:

- The request body is exact, both headers match byte for byte, and no `Authorization` is sent.
- A request with no envelope or binding is not sent.
- The two 403 codes differ from each other and from a plain refusal.
- An answer with no text, in several shapes, is a retryable protocol error.
- The wait asked for is passed on and bounded, and a refusal's words are cut.
- A redirect is not followed. A timeout and a closed port fail cleanly. An answer over the bound is not read.
- A bad base URL is refused at build, `Debug` redacts the address, and several endpoints work.
- A named reasoning effort goes out as `reasoning.effort`. With none named the body has no such member.
