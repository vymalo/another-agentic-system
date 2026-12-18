# The model pick (ADR 0086)

`create_thread_with_pick(thread, agent, text, parts, pick)` and `post_message_with_pick(thread, client_message_id, text, parts, pick)` name the model and reasoning effort. `App` checks the pick against the agent's live card before writing: `AppError::PickNotOffered`, or `CardUnavailable` when the card cannot be read. With a client message id a retry is the message already logged.

`tests/engine.rs` runs pick and live words through `orch-agent-adam`'s `EngineAgentClient` with a scripted model: the picked model reaches the model, an unlisted one fails with nothing written, and reasoning and reply stream live, then the log holds them whole.
