# Prompt statement (v1): purpose and roles

Part of [A2A extension: prompt statement (v1)](../prompt-statement-v1.md).

## Purpose

A model gateway wants to know, for every model call, **which person** it is for and **which message** of which thread it answers. The agent sees only an A2A message. The person's device signs each prompt. The orchestrator forwards the signature with the message, the agent sends it on every model call, and the gateway verifies it.

## Who does what

| Side | Does |
|---|---|
| Person's device | Signs the prompt: a `COSE_Sign1` envelope whose payload is `p` ([the prompt signature](../agui/inbound-ag-ui-core-input-continued.md)) |
| Orchestrator | Checks the envelope at intake **without cryptography** (shape, `iat`, `p` against the request as received), keeps it with the message, writes `metadata[URI]` when the live card lists the URI. Signs nothing |
| Agent | Forwards envelope and binding on every model call (adam: `Prompt-User-Signature` and `Prompt-Binding`) |
| Gateway verifier | Checks `SHA-256(binding) == p`, `iat`, the device certificate and the signature |

