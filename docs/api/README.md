# API contracts

What the orchestrator says to the outside, one page per contract. The event log is the source of truth;
every page below is a view of it or of a decision about it ([`../architecture.md`](../architecture.md)).

Start with [`extensions.md`](extensions.md) for the A2A extensions, [`chat.cstack`](../../orchestrator/schema/chat.cstack) and [`public.cstack`](../../orchestrator/schema/public.cstack) for the chat API and [`agui.md`](agui.md) for the AG-UI binding. The icons are the legend under "Status icons" below.

## Contract pages by topic

Each page has a table of its contracts: what each one is, and its status. The icons are the legend under "Status icons" below.

- [`contracts-service.md`](contracts-service.md): the chat API schemas, the AG-UI binding, the wire of every endpoint, sign-up, limits, the kill switch and configuration.
- [`contracts-threads.md`](contracts-threads.md): message text and parts, mentions, steering, streaming, history, search, export and notifications.
- [`contracts-agents.md`](contracts-agents.md): the A2A extensions an agent sends and receives: steps, thread tools, the UI catalog, questions, approvals, modes and tiers.
- [`contracts-trust.md`](contracts-trust.md): signed tool requests, signed turns, the prompt statement and the model path.
- [`contracts-person.md`](contracts-person.md): a person's prompts, projects, schedules, teams, missions, memory and files.

## Optional A2A extensions the orchestrator speaks

The whole list, with who uses each, is in [`extensions.md`](extensions.md).

Each is optional, in the pattern of [ADR 0008](../architecture/09-architecture-decisions.md): an agent
lists it in its card, the orchestrator reads the card on every send (never cached), an agent without it gets plain
A2A, and nothing breaks when it is removed. The URIs follow the release-channels extension of
another-agentic-platform (`docs/extensions/release-channels-v1.md` in that repository):
`https://agents.vymalo.com/a2a/extensions/<name>/v1`, decided on the owner's delegation on 2026-10-01. A breaking
change is a `v2` URI and a new page, not an edit.

The orchestrator reads the extensions of a live card into one closed set, and the AG-UI capabilities document lists
each listed one under `custom` (see [`agui.md`](agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)), so the web can flag an agent that
lacks one before the person sends a message that needs it.

## The chat API is CrateStack RPC

Since 0.18 the chat API is served only as procedures: [`chat-rpc.md`](chat-rpc.md) says how a call, its arguments and its errors look.

## Status icons

One legend for every status table of the documentation (the same table is in the structure file the sites share). The word stays beside the icon, so nothing is carried by the icon alone.

| Icon | Word | Means |
|---|---|---|
| ✅ | built | every side named is built, and a `dev/` scenario ran it against the pinned real agent image (a scripted model is fine) |
| ⚠️ | partial | partially: the cell says what is missing |
| ❌ | not supported | not supported |
| 🚧 | planned | in progress or planned |
| 🧪 | experimental | every side is built, but the halves have met only mocks |
| ➖ | n/a · retired | not applicable, or retired |
| 🔒 | needs a role | needs a permission or a role |
