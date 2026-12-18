# Version 6: Stack, Tabs and Accordion

Group 2 (`Stack`, `Tabs`, `Accordion`; status components on [the next page](status.md)). None sends anything. Each child of a `Stack`, `Tabs` or `Accordion` is a component id of the same surface, walked and checked like any reference: a child not yet in the surface makes it pending; a child that holds its own parent is a cycle (rule `cycle`). A state is always said in words beside its icon.

| Component | Properties (the rest are rejected) | Limits | Drawn as |
|---|---|---|---|
| `Stack` | `children` (required); `direction` (`horizontal`, the default, or `vertical`); `gap` (`none`, `small`, `medium` the default, `large`); `align` (`start`, `center`, `end`, `stretch`); `justify` (`start`, `center`, `end`, `between`); `wrap` (`true` the default, or `false`); `weight` | 1 to 50 children | children in a row or column; a row wraps on a phone so the page never scrolls sideways. Use it instead of `Column` for a row |
| `Tabs` | `tabs` (required): `label`, `child` | 1 to 8 tabs; label 60 | tabs moved by the arrow keys; only the open tab's child is drawn |
| `Accordion` | `items` (required): `title`, `child`; `multiple` | 1 to 20 items; title 200 | sections closed until pressed (`aria-expanded`), one open at a time unless `multiple`; a closed child is not in the page |
