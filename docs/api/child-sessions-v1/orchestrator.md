# Child sessions: 8. What the orchestrator does

Part of [child sessions (v1)](../child-sessions-v1.md). In full: [ADR 0072](../../architecture/09-architecture-decisions.md).

- **Activates** on every message to an agent whose live card lists it well formed. The capabilities document says so: `custom[<URI>] = {agents: [{name, description, config?}], maxOpen}` ([`agui.md`](../agui/reading-a-shared-thread/capabilities-document.md#capabilities-document)). The web draws the start form from name and description alone.
- **Child threads.** A session is found on `opened`, in a sessions object, or in the answer to a person's `start`. The orchestrator makes a child thread under the parent for it, bound to the child context. It follows each round as an observed job. Steps, text and usage go to the child thread's log only.
- **The person** writes in a child thread (sent to the child context). Stop is `CancelTask`; "Close" is [section 6](closing.md); "New subagent" is [section 4](start.md). A refusal reaches the person in the agent's words. A start's in the parent's log (`child_session_start_ended`), a message's as the failed job of the child thread.
- **Polling.** It polls the parent task every 5 seconds while it runs, so sessions are learned before an agent sends events.
- **Bounds.** It refuses a whole object or event that has any of these:
  - a blank or control-character id or name.
  - a context id two sessions share, or the parent's own.
  - a round whose `parentContextId` is its own.

  A description is cleaned and cut to 256 characters.
