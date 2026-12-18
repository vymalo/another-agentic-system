# AG-UI binding: Verification (the gate) (3 of 12)

[All parts](../verification-the-gate.md)

- **`STATE_SNAPSHOT`** carries `job` (see [Metadata and state](../vymalo-schemas-continued-2/metadata-and-state.md#metadata-and-state)) whenever the gate requires
  something; a thread without a gate has no `job` and its stream is exactly what it was before the gate existed.
  `verifying` is projected from the agent's `completed` on such a thread: the log has no `thread_state` for it. The one
  exception is an agent that pushed nothing (no `branch` artifact, none refused, no commit pushed by an earlier attempt of the job): the gate does not
  apply to an answer, the thread is `done` at once, and the projection says no `verifying` and no card
  ([ADR 0018](../../../architecture/09-architecture-decisions.md)).

- **`vymalo.check`** is one card per source in one verification of one attempt. Its id is derived from the log
  (`check-<attempt>-<verification>-<source>`), and every snapshot of it says `replace: true`, so a `pending` card is
  replaced by its answer; a second verification of the same attempt (the user wrote, or a held answer was given) is a
  card of its own, at its own place in the transcript. `findings` and `summary` are
  text from a tool or a reviewer: a renderer shows them as text, never as markup or instructions.
