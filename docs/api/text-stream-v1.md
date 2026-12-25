# A2A extension: text stream (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/text-stream/v1`
- **Status:** ✅ built · **Amended ([ADR 0044](../architecture/09-architecture-decisions.md)):** a chunk may say `"kind": "reasoning"`. **Roll the orchestrator out before the agents.**
- **Decided in:** [ADR 0027](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md). **Defined by:** the orchestrator. **Used by:** agents that stream a model's words.

## Purpose

An agent can send its reply **as it is written** and say **once** what the whole reply is. The screen shows the words growing while the log holds the final text.

## Who does what

- **Agent:** sends the reply as transient **chunks** and states the **whole text once** in a durable status message.
- **Orchestrator:** activates the extension only for an agent whose live card lists it. It **relays** chunks, never stores them, and logs the whole text once as an `agent_message`.
- **Screen:** shows the words as they come, then the final message.

A stream starts at its first chunk (offset 0) and ends at `lastChunk: true`. It is logged as one `agent_message` when a status states the whole text. An `abandoned` last chunk logs nothing. A stop logs the words so far, marked `stopped`.

## More

- [The card and activation](text-stream-v1/card.md), [chunks](text-stream-v1/chunks.md)
- [The whole text](text-stream-v1/whole-text.md) and [its purpose](text-stream-v1/purpose.md)
- [What the orchestrator does with a chunk](text-stream-v1/relay.md)
- [The words of a stopped reply](text-stream-v1/stopped.md)
- [Drawings](text-stream-v1/drawings.md): an interface while it is written
- [Reasoning and verification](text-stream-v1/6-reasoning.md)
