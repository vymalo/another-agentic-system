# Questions (v1): card, activation and flow

Part of [A2A extension: questions (v1)](../questions-v1.md).

## 1. The card

An agent that asks sets lists the extension. It has no `params`: version 1 fixes the limits.

```json
{"capabilities": {"extensions": [
  {"uri": "https://agents.vymalo.com/a2a/extensions/questions/v1"},
  {"uri": "https://agents.vymalo.com/a2a/extensions/child-sessions/v1", "params": {"agents": [{"name": "researcher"}]}}]}}
```

The orchestrator reads the live card for every message and caches nothing. An option's `explore` needs `child-sessions/v1` too.

## 2. Activation

A client activates the extension with the `A2A-Extensions` header. The orchestrator activates it on every request to an agent whose live card lists it.

- **Activated:** the agent MAY pause with a set, and the answer comes back as a data part.
- **Not activated:** the agent MUST NOT send a set. It pauses with a text question and reads the answer as text.

## The flow

![A question set, from ask to answer](flow.svg)

The set stays open (`Waiting`) through steps, Back, Skip and a refused `resume`. It ends in one of four ways.

- **Answered:** Send, or a message typed in the composer as words.
- **Skipped:** Not now. The agent goes on without.
- **Sent back:** Dig deeper on an option. The agent digs, then may ask a new set.
- **Cancelled:** Stop.
