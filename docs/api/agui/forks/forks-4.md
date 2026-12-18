# AG-UI binding: Forks (4 of 13)

[All parts](../forks.md)

- **The UI catalog starts empty.** The projection forgets the catalogs the copy recorded, so `thread.uiCatalog` is absent
  from the marker on and the first message that carries one sends it in full (ADR 0023): the fork's agent has been sent none.

- **An edit** (`kind: "edit"`) is the same copy up to just before a person's message, then `thread_forked`, then the
  replacing message in the same commit: the frames above, then the new run (`user_message`, `job_started`, the agent's
  events) with `jobNumber` and `forkedFrom` in every snapshot.

- **Regenerate the last answer** is an edit of the person's message that began the newest turn with its own words and no
  `tier`; the recipe, and when a client should not offer it, is in `forkThread` of the [contract](../../../../orchestrator/schema/chat.cstack).
