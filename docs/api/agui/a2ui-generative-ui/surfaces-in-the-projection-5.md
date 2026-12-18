# AG-UI binding: A2UI (generative UI) (14 of 14)

[All parts](../a2ui-generative-ui.md)

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: surfaces in the projection
  [*] --> Live: first operation for a surfaceId (a2ui-seq is its message id)
  Live --> Live: operation, snapshot of the whole surface
  Live --> Live: createSurface, the surface starts over (earlier operations dropped)
  Live --> Capped: more than 256 KiB of alive operations
  Capped --> Capped: later operations are not shown
  Capped --> Live: createSurface, and the new copy fits
  Live --> Deleted: deleteSurface (its snapshot ends in the delete)
  Capped --> Deleted: deleteSurface
  Deleted --> Live: a later operation, a new surface under a new message id
  Deleted --> [*]
```
