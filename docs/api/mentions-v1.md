# A2A extension: mentions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/mentions/v1`
- **Status:** ✅ built · the orchestrator (checks, `user_message` event, the job's mentioned set, metadata to the agent, capabilities key, projection), `ask_agent`, and the web's composer and asked-agent cards. `dev/mentions-e2e.sh` runs the pinned image on a scripted model.
- **Decided in:** [ADR 0026](../architecture/09-architecture-decisions.md) (option A), [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that coordinate others (`adam-agent`, adam-coder). Coordination is the tool [`ask_agent`](thread-tools-v1/ask-agent.md#ask_agent) of `thread-tools/v1`.

## Purpose

The owner's example: "@researcher first check for data, @browser look for pictures, and then @coder will plot the whole thing." The orchestrator has no model to read "first … then"; the addressed agent does. The orchestrator makes sure **who was meant** is not a guess: the composer sends **structured references**, the orchestrator checks them against the registry before any write, and the addressed agent receives them.

An agent that does not list it gets the text as is, labels included; the web says so before sending.

![A mention from composer to ask](mentions-v1/flow.svg)

## Parts

- [The card](mentions-v1/card.md) and [a mention](mentions-v1/reference.md): the reference members, UTF-16 offsets.
- [The checks](mentions-v1/checks.md) and [the mentioned set](mentions-v1/mentioned-set.md).
- [4 and 5](mentions-v1/4-what-the-agent-receives.md): what the agent receives, the log and the screen.
