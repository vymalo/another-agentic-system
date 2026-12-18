# Mentions: in the log and on screen

Part of [mentions (v1)](../mentions-v1.md).

The `user_message` event carries `mentions` ([`chat.cstack`](../../../orchestrator/schema/chat.cstack), `Mention`). Each has `tierCap` when a role of the person caps the mentioned agent ([ADR 0061](../../architecture/09-architecture-decisions.md)). The orchestrator sets it when it checks the message. A client that sends it is refused as an unknown member, and the agent is never told it. The ask runs under the highest tier the asked agent offers within the cap.

Every agent that works on the message appears nested under the step that started it, because every ask is a child task of the thread ([ADR 0025](../../architecture/09-architecture-decisions.md)).

## A form ends the ask

An asked agent's form is not a model's to answer. When the agent shows an interface and waits, the ask ends with `form: true` (`ask_finished`), its task is cancelled, and it is not asked again in that job ([`ask_agent`](../thread-tools-v1/ask-agent.md), [ADR 0026](../../architecture/09-architecture-decisions.md)). A person who wants to answer talks to that agent in their own thread.

An ask is sent the job's UI catalog when the thread has one. So any question with choices is a form and ends the ask, even one a model could answer.

Known gap: an agent that asks in words, ignores the catalog, or runs in a thread with no catalog ([ADR 0026](../../architecture/09-architecture-decisions.md)).

What was [checked, and what was not](checked-against.md).
