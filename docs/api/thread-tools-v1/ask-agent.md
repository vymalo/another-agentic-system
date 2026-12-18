# Thread tools: `ask_agent`

Part of [thread tools (v1)](../thread-tools-v1.md).

Built 2026-10-03 (slice 10, PR-21). Decided in the status note of [ADR 0026](../../architecture/09-architecture-decisions.md) (option A: the addressed agent coordinates); the references are [`mentions-v1.md`](../mentions-v1.md).

The addressed agent asks an agent the person mentioned to do part of the work and waits for its answer. The orchestrator runs the asked agent as a child task of the same thread, in a context of its own, with its steps nested under the asking agent's step, and returns its result to the call with progress notifications.

**The access tier of an ask** ([`access-tier-v1.md`](../access-tier-v1/orchestrator-messages.md), ADR 0061): the thread's tier is not passed down and `ask_agent` takes no tier argument. What passes is the cap of the person's roles on the asked agent, pinned on its mention. The orchestrator sends the ask under the highest tier the asked agent's live card offers within the lower of its `default` and that cap. It fails (no task starts, `ask_finished` says why) when the card has no tier that low or lists the extension badly. A person with no cap asks under none, and an agent whose card lists no tier is asked as before.

More: [when it is offered](ask-agent-offer.md).
