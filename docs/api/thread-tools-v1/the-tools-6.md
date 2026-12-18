# A2A extension: thread tools (v1): The tools, part 6

Part 6 of [A2A extension: thread tools (v1): The tools](the-tools.md).

| Slice | Tools | Provider | Contract |
|---|---|---|---|
| built (2026-11-29, ANR-644) | `secret_collect`: a key a person pasted is checked, proved **once** against its provider and only then kept in the vault; the agent gets `{name, version, where}` and never the bytes. `main` only (an asked agent is offered none and a call by name is `not_main_caller`, before the arguments are read). A refusal is a tool error whose text starts with a code (`invalid`, `key_malformed`, `key_rejected`, `unavailable`). | secrets (a provider, `SecretCollect`, mounted by a composition root that has a `VaultStore` and a `KeyProver`) | [below](secret-collect.md#secret_collect), [ADR 0083](../../architecture/09-architecture-decisions.md) |

An agent should expose to its model **every tool the endpoint lists, under the listed name**, and re-read the list at
each model turn: it is not hard-wired to `get_ui_catalog`.

Next: [part 7](the-tools-7.md).
