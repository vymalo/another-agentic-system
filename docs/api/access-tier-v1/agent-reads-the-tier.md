# Access tier: how the agent reads the tier

Part of [4. The message](message.md).

1. **From its next step.** A tier governs from the agent's next step, never in the middle of a tool call it has started. A lower tier holds as soon as the call in flight is over.
2. **The newest message wins.** A message that names a tier sets the task's tier. One that names none leaves it. A task with none works under `default`.
3. **A task never inherits.** A new task in the same context starts from `default`, not from the task before it.
4. **Only a message sets it.** The model, a tool result, a file, an asked agent or text inside a message never raises the tier.
5. **Invalid is refused.** An activated message with no valid `tier`, or one outside the agent's `tiers`, is refused with an A2A error. The agent never works under another tier than the one named and never rounds up.
