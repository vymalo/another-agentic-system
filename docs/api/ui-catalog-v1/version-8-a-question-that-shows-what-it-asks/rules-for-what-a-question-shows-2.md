# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (6 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

| Result | When |
|---|---|
| `expansion` | the shown component is also placed in the surface in another way: **reached from `root`** by the `children` of a `Column`, a `Stack` or another container, the `child` of a `Button` or a card, the `child` of an entry of the `tabs` of a `Tabs` or of the `items` of an `Accordion`. Only what `root` reaches counts: a container that nothing reaches does not place anything |
| `artifact` | a shown `Image` names a file the thread does not hold, or one that is not an image: the rule of [`Image`](../1-the-catalog/version-3-slice-4-version-2-plus-cards-and-m-2.md#version-4-adr-0032-version-3-plus-image) |

When several rules fail, the result is that of the first step of this order that fails:
