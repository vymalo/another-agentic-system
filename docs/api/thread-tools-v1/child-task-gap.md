# Thread tools: the known gap in ask forms

Part of [continuing an ask, and forms](child-task-forms.md).

**Known gap, narrowed, not fixed.** These cases still end `input_required` with no interface, and the asking model can answer their question, a consent included:

- a question in words (no `choices`).
- an asked agent that ignores the catalog or accepts no inline catalogs.
- a thread with no catalog or no `Choices`.

That consent is protected only once the agent refuses to park on it in a run another agent started. Adam-coder does since adam-rs #115 (`8847c28`, in the pin since 2026-10-17): its consent tools ask nobody there. That needs the token ([the message](the-message.md)).

Decided 2026-10-17 on the owner's choices "end the ask" and "send asks the catalog". Showing the form to the person is not built ([ADR 0026](../../architecture/09-architecture-decisions.md)). The orchestrator does not read a message's words for an agent's convention of a form answer. Taking none from a text part is the agent's duty.
