# Model relay (v1): purpose and roles

Part of [A2A extension: model relay (v1)](../model-relay-v1.md).

## Purpose

Today an agent holds its own endpoint and key. The orchestrator cannot choose the model for a thread, stop a thread that spends too much, or see what a call cost. With this extension the agent asks the orchestrator for a model: **one OpenAI-compatible endpoint per thread**, opened by a token. The orchestrator forwards with **its own key**, records usage, enforces a budget and serves the model the person picked. **No model key ever travels in A2A.**

An agent whose card does not list it uses its own model, and the web shows no model chip. The owner's brief (2026-10-11): more concepts like thread-tools, for the permission tier, the network tier and "the raw model and OpenAI compatible server configuration".

## Who does what

| Part | Does |
|---|---|
| Agent | Lists the extension. When a message activated it: sends model calls to `{url}/v1/chat/completions` with the token as API key, reads `/v1/models`, and does not report those calls again through `usage/v1` |
| Orchestrator | Activates it only when the live card lists it and a relay is configured. Mints the token, serves both routes, resolves the model, checks the budget, forwards, passes the stream through, records one `model_usage` per call. Never logs a prompt or answer |
| Model server | Any OpenAI-compatible endpoint in [`models.endpoints`](../config.md). Knows nothing of threads or people |
| Web | Shows a model chip for an agent that lists it, and sends the pick with each message |

