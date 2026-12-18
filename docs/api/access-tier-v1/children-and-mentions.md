# Access tier: children and mentions

Part of [6. Messages the orchestrator sends](orchestrator-messages.md).

**A parent's tier is not passed to children. The person's cap is.** The orchestrator sends no tier on:

- a verifier's task, or another agent's task it starts.
- an [`ask_agent`](../thread-tools-v1/ask-agent.md) child, when no role of the person caps the mentioned agent.

An asked agent then works under its own default.

A mention must not bypass the person's role. The orchestrator pins on the mention the cap of the person's roles on that agent (`mentions[].tierCap`, written by the application, never read from a client). The dispatcher asks under the highest tier the asked agent's card offers within the lower of its `default` and the cap. A thread at `bypass` whose person is capped at `plan` on the coder asks it at `plan`.

An agent that offers no tier within the cap, or lists the extension badly, is not asked: no task starts and `ask_finished` says why. A card that lists no tier is asked as before.

Each agent decides what its own children may do ([ADR 0050](../../architecture/09-architecture-decisions.md)). A2A delegation stays plain.

Why: a permission that flows down a delegation needs every agent on the way to understand it. The first that does not breaks the model, and ties the orchestrator to one vendor's idea of a permission. It could not enforce it either: it cannot see inside a task. The price: a person who picks `plan` trusts the agent to keep its helpers to it ([duty 1](agent-duties.md)). The log shows what each agent did.
