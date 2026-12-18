# Configuration and timeouts

No Cargo features, no environment variables. Bearer tokens arrive in `AgentTransport::A2a { card_url, bearer }` (the binary resolves `tokenEnv` from `AGENTS_FILE`). An `AgentTransport::Local` endpoint gets `AgentError::Unsupported` from every operation, never dereferenced as a card URL.

**Timeouts.** `A2aConfig::default()` has a card read of 5 s, connection 10 s, a quiet response 90 s, `call_timeout` 75 s. `call_timeout` bounds the opening of a message stream and every unary call, covering a send to a sleeping cloud agent (ADR 0132). The platform holds the request up to its 60 s wake, leaving the agent 15 s for its first answer.
