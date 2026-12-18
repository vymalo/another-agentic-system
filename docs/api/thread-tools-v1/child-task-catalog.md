# Thread tools: the forms catalog sent to an ask

Part of [continuing an ask](child-task-forms.md).

**The ask is sent a forms catalog derived from the job's** (ADR 0026, third note, 2026-10-17). The `Choices` of the thread's current catalog alone, under `<catalog id>/forms`, with the thread's version and its own digest ([`ui-catalog-v1.md`](../ui-catalog-v1/4-in-the-log/the-forms-catalog-of-an-ask.md#the-forms-catalog-of-an-ask)). It is derived at each send, never recorded. Sent only to an agent whose card lists `ui-catalog/v1`, inline only to one that accepts inline catalogs (any other gets a reference it cannot resolve). None when the thread has no catalog or it has no `Choices`. So an asked agent asking the person something with choices (adam-coder's consent is one) draws a form and the ask ends with `form`, and it can draw nothing else.

The cost, accepted by the owner. Every question with choices ends the ask, even one the asking model could have answered, and the model tells the person to talk to that agent directly. A claim that re-attaches after a crash or broken stream cannot know what it drew, so it takes any `input_required` or `auth_required` end for a form, a question in words included, and the agent is refused for the rest of the job.
