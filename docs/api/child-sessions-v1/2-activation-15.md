# A2A extension: child sessions (v1): 2. Activation, part 15

Part 15 of [A2A extension: child sessions (v1): 2. Activation](2-activation.md).

- The edit is reported as a `round` event whose session object carries the **whole** config from then on, not the patch, and the
  session object of its round's task carries the same. The parent's model edits through the agent's `subagent_edit`; the person
  through this member.
- An `edit` sent to a parent context, or one naming a `taskId`, is `InvalidParams`.

Next: [part 16](2-activation-16.md).
