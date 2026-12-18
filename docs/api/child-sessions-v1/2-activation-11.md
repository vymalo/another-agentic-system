# A2A extension: child sessions (v1): 2. Activation, part 11

Part 11 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

- The answer is **round 1's task**, in the new child context (its `contextId` is the session's; the client adopts it, as
  [ADR 0055](../../architecture/09-architecture-decisions.md) has a thread adopt its context). If a parent task is running, it
  also reports `opened` with `by: "person"`; if none runs, the round's own task is where the client follows the session (section 5).
  When the round ends, the parent agent learns its report, marked as the person's, at its
  next step, now or in its next task (adam-rs ADR 0045 decisions 3 and 7). **The report says only that the person's round happened
  and what it produced** (its final state and the helper's answer); the person's message is not in it and stays in the child
  context.
- Refused with an A2A error, nothing started: an unknown agent, a missing, blank or too long description, `maxOpen` sessions
  already open, the agent's limit of working rounds reached in the parent context, a `config` outside the helper's limits, or a
  `start` that is not an object of those members (section 7).

Next: [5. Talking to a session](2-activation-12.md).
