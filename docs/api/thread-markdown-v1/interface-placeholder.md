# Thread as Markdown: the interface placeholder

Part of [thread as Markdown (v1)](../thread-markdown-v1.md).

`[Interface: <types>]` lists the component types the surface holds after its operations, in the order each was first defined, once each, separated by `, `.

- `Column`, `Stack` and `Text` are left out. A surface of layout and text lists its non-layout types, so `[Interface: Text]` is possible.
- A surface of only layout lists its layout types in the same order: `[Interface: Column]`, `[Interface: Column, Stack]`.
- With no component at all it is `[Interface]`. So is a surface deleted in the same turn.
- Only letters and digits of a type are kept, because the operations are the agent's.
- A later definition of a component replaces the earlier one. `createSurface` starts the surface over and `deleteSurface` removes it.

Copy puts the same line on the clipboard where a surface was ([the recipe](client-recipe.md)).
