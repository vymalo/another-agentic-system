# A2A extension: agent mode (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/agent-mode/v1`
- **Status:** 🚧 planned · adam serves it (adam-rs `2c2b551d`: a coder card with `build` and `plan`); **the orchestrator's side is not built**. It reads no card entry for it, activates nothing, checks nothing, logs nothing, and no `dev/` scenario has run it. The pinned coder (`dev/coder/UPSTREAM`, `9f90f1e`) predates that commit.
- **Decided in:** [ADR 0109](../architecture/09-architecture-decisions.md); the wire is adam's (adam-rs ADR 0039, answer 3).
- **Defined by:** adam-rs writes the wire, this system the orchestrator's side. **Used by:** agents that work in more than one way (adam's coder: `build`, `plan`), the orchestrator and the web.
- **Not this:** the [access tier](access-tier-v1.md) limits what the agent may do and caps every mode; a mode is a way of working the agent defines. Model and effort are [`model-pick-v1.md`](model-pick-v1.md).

## Purpose

An agent may declare **modes** (a prompt, tools and rules of its own, over the agent's), one the default. A person picks one for a message, or for a thread. An agent that lists none is plain A2A.

![What the orchestrator checks](agent-mode-v1/flow.svg)

## Parts

- [The card, the message and the capabilities](agent-mode-v1/card-and-message.md).
- [The client](agent-mode-v1/client.md) and [the hold rule](agent-mode-v1/hold-rule.md).
- [What the orchestrator checks and stores](agent-mode-v1/checks.md) and [security](agent-mode-v1/security.md).
- [What the build changes](agent-mode-v1/build.md) and [conformance, verified](agent-mode-v1/conformance.md).
