# Thread tools: the forms catalog sent to an ask

Part of [continuing an ask](child-task-forms.md).

**The ask is sent a forms catalog derived from the job's** (ADR 0026, third note, 2026-10-17).

- It is the `Choices` of the thread's current catalog alone, under `<catalog id>/forms`, with the thread's version and its own digest ([`ui-catalog-v1.md`](../ui-catalog-v1/4-in-the-log/the-forms-catalog-of-an-ask.md#the-forms-catalog-of-an-ask)).
- It is derived at each send and never recorded.
- It goes only to an agent whose card lists `ui-catalog/v1`, and inline only to one that accepts inline catalogs. Any other gets a reference it cannot resolve.
- There is none when the thread has no catalog or it has no `Choices`.

So an asked agent asking the person something with choices (adam-coder's consent is one) draws a form, and the ask ends with `form`. It can draw nothing else.

The cost, accepted by the owner: every question with choices ends the ask, even one the asking model could have answered. The model then tells the person to talk to that agent directly.

A claim that re-attaches after a crash or broken stream cannot know what it drew. It takes any `input_required` or `auth_required` end for a form, a question in words included. The agent is refused for the rest of the job.
