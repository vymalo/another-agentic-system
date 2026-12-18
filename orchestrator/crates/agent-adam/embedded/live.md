# Live events only, and reasoning

- **Live only.** Steps, live text, reasoning and usage are live engine events. If a run moves on while no stream follows (the application restarted, the dispatcher has not re-attached), `get_task` reads back state and answer only. The engine keeps no history of steps.
- **Reasoning needs the model client to ask.** With `adam-model-responses`, build the client `with_reasoning_summary(Some(ReasoningSummary::Auto))`, or no `ReasoningDelta` comes. The setting is sent on every request (unverified whether a provider refuses it for a non-reasoning model).
