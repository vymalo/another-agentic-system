# API contracts

One page per contract the orchestrator speaks ([architecture](../architecture.md)).

Start with [extensions](extensions.md), [`chat.cstack`](../../orchestrator/schema/chat.cstack) and [`public.cstack`](../../orchestrator/schema/public.cstack) (the chat API, [CrateStack RPC](chat-rpc.md) since 0.18) and [AG-UI](agui.md).

## Contract pages

- [service](contracts-service.md): chat API, wire, sign-up, limits, configuration.
- [threads](contracts-threads.md): messages, streaming, history, search, export.
- [agents](contracts-agents.md): what an agent sends and receives.
- [trust](contracts-trust.md): signing and the model path.
- [person](contracts-person.md): prompts, teams, memory, files.

## Optional A2A extensions the orchestrator speaks

The list is in [extensions](extensions.md). Each is optional ([ADR 0008](../architecture/09-architecture-decisions.md)): an agent lists it in its card (read on every send) or gets plain A2A. URIs are `https://agents.vymalo.com/a2a/extensions/<name>/v1`.

AG-UI [capabilities](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document) list each extension of a live card under `custom`.

## Status icons

The legend of every status table.

| Icon | Word | Means |
|---|---|---|
| ✅ | built | built, and a `dev/` scenario ran it on the real agent image |
| ⚠️ | partial | see the cell |
| ❌ | not supported | not supported |
| 🚧 | planned | in progress or planned |
| 🧪 | experimental | built, but the halves met only mocks |
| ➖ | n/a · retired | not applicable, or retired |
| 🔒 | needs a role | needs a role |
