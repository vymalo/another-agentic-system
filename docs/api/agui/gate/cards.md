# Gate cards

- **`STATE_SNAPSHOT`** carries `job` ([state keys](../schemas/state.md)) whenever the gate requires something. A thread without a gate has no `job` and its stream is as before the gate existed.
- **`vymalo.check`** is one card per source in one verification of one attempt. Its id is `check-<attempt>-<verification>-<source>` and every snapshot says `replace: true`, so a `pending` card is replaced by its answer. A second verification of the same attempt (the user wrote, or a held answer was given) is a card of its own. `findings` and `summary` are text from a tool or a reviewer.
- **`vymalo.rework`** content is the event's `{attempt, maxAttempts, findings}`; its id is `rework-<attempt>` (from job 2, `rework-j<job>-<attempt>`). `verification` in a check id counts the agent's `completed` events under the gate, from 1.

## Rendering rules

What the web does and another consumer should:

- A `vymalo.check` card is replaced in place by its message id.
- A `stale` card is muted and marked, because it decided nothing.
- The status is words first (passed, failed, pending), colour second.
- `findings`, `summary`, `name` and `commit` are plain text, never markdown or HTML. A long finding is cut with a control to read the rest.
- An unknown field is ignored. A payload without a `source`, an `attempt` and a known `status` (for `vymalo.rework`, an `attempt` and `maxAttempts`) draws nothing.
- The counter "attempt/maxAttempts" is shown only while `job` is present.
