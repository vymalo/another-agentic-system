# Models (ADR 0065, 0123)

- `ChatRequest` carries the person's `SignedPrompt` (envelope and binding) and no run id. `ModelError` has `PromptExpired` and `PromptInvalid` for the gateway's two 403s.
- `ChatModel::answer` returns `ChatAnswer { text, tokens: Option<TokenCounts> }`. Provided: `complete` with no tokens. `orch-model-openai` overrides it. A count the endpoint did not give is never made up.
- `ScriptedModel::then_answer_spending` and `ModelStep::Counted` (a new variant); `ModelFixture::will_answer_spending` is required.
- `ModelForwarder` (ADR 0063) passes one chat call on to the endpoint and gives its answer back as a stream of bytes. `ScriptedForwarder` is the scripted one, and `testkit::model_forwarder` holds the suite every implementation passes.
