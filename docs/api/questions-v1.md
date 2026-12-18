---
sidebarTitle: "Questions (v1)"
---

# A2A extension: questions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/questions/v1`
- **Status:** ⚠️ partial · **proposed (2026-12-06)**, for the owner to accept. Built: the orchestrator's A2A side (events, interrupt, answer and its checks) and the web's stepper ([Questions in the chat](../../web/QUESTIONS.md)). Not built: the embedded adapter and the apps. Shape, limits and codes here are the proposal.
- **Decided in:** [ADR 0129](../architecture/09-architecture-decisions.md) (proposed), pattern [ADR 0008](../architecture/09-architecture-decisions.md). **Defined by:** this system. **Served by:** agents that ask the person (adam-rs first). **Used by:** the orchestrator and clients that draw the questions.
- MUST, SHOULD and MAY are as in RFC 2119.

An agent that needs the person to decide asks a **question set**: one to eight questions of fixed kinds. A client draws them a step at a time and answers as data. Without the extension, text still works. [Purpose and words](questions-v1/purpose.md).

More: [the card, activation and flow](questions-v1/card.md), [the set, questions and options](questions-v1/set.md), [the limits](questions-v1/limits.md), and [part 2](questions-v1/2-answers-and-helpers.md): the answer, checks and codes, the agent's tool, helpers.
