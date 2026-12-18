# 8. What the web does with a surface

`prepareSurface` (ADR 0013's validator) is given the web's catalog and, when known, the thread's version and files:

1. The surface's catalog is the first `createSurface.catalogId` (absent: the basic catalog).
2. **Ours.** Every component is a key of the web's catalog. Each instance is validated against its schema, the uniqueness rules and the URL rule. An `Image` and a Choices option picture must name an image file of this thread, else rule `artifact`. The rule is in ([Image](../components/basics.md), [Choices](../questions/choices-rules.md), `FileCard` in [code and files](../components/code-and-files.md), [media](../components/media.md)). A Choices is checked for the rules JSON Schema cannot say: counts by type, defaults, `min` and `max`, [version 7's](../questions/kind-rules.md) and [version 8's `show`](../version-8/show-rules.md). The components a question shows are walked with it and refused (`schema` or `expansion`) as those rules say. A [plan](../version-8/plan.md) that holds anything answerable is refused, rule `action`.
   **Only the operations from the surface's last `createSurface` are read** and counted against the size ([rule 2](../version-8/surface-again.md)). Custom components are lowered to `vymalo.Choices`, `vymalo.Cards`, `vymalo.Mermaid`, `vymalo.Image` and the 19 components of version 6, so the converter keeps them.
