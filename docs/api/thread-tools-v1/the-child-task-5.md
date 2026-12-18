# A2A extension: thread tools (v1): The child task, part 5

Part 5 of [A2A extension: thread tools (v1): The child task](the-child-task.md).

**The ask is sent a forms catalog derived from the job's** (*2026-10-17, third note of ADR 0026*). It holds the `Choices` of the thread's current catalog alone, under `<catalog id>/forms`, with the thread's version and a digest of its own ([`ui-catalog-v1.md`](../ui-catalog-v1/4-in-the-log.md#the-forms-catalog-of-an-ask)). It is derived at every send and never recorded. It goes only to an agent whose card lists `ui-catalog/v1`. It goes inline only to one that accepts inline catalogs, and any other gets a reference it cannot resolve. There is none when the thread has no catalog or its catalog has no `Choices`. So an asked agent that asks the person something **with choices** (adam-coder's consent is one) draws a form. The ask ends with `form`, and can draw nothing else. *The cost, accepted by the owner:* every question with choices ends the ask, even one the asking model could have answered. The model tells the person to talk to that agent directly.

Next: [part 6](the-child-task-6.md).
