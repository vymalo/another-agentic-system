---
title: "Chat API reference: how a call works"
---

# How a call works

[Index](../reference.md).

| | Signed in | No sign-in |
|---|---|---|
| Call | `POST /rpc/procedure.<name>` | `POST /public/rpc/procedure.<name>` |
| Schema | `chat.cstack` | `public.cstack` |

- **Arguments.** A path value is an argument of the same name, a query value an optional one, a body the argument `body`. A header the call reads is an optional argument (`promptUserSignature`, `lastEventId`). `?` marks an optional one.
- **Results.** The result is the answer's body. No body answers `NoContent`, which is `{}`. A list is an array.
- **Kinds.** A *query* reads and a *mutation* changes state. A *stream* answers `AguiFrame` items ([ADR 0118](../../architecture/09-architecture-decisions.md)) until it ends.
- **Batch.** `chat.cstack` is served as five modules (conversation, collab, agents, identity, projects). A `POST /rpc/batch` holds the operations of one module. A batch of two is refused with 400 `BAD_REQUEST`, and no frame runs.
- **Times** are RFC 3339 text. The [`orch-rpc` README](../../../orchestrator/crates/rpc/README.md) maps a refusal to its status.

Files and the routes that are not calls are on [their page](files-and-plain-routes.md).
