# A2A extension: UI catalog (v1): The checklist (1 of 2)

[All parts](../the-checklist.md)

## 1. The catalog (continued)

#### The checklist

`Checklist` ([version 6](../version-6-code-and-files/version-6-code-and-files-4.md#version-6-structure-and-status)) gains in version 8:

| Member | Meaning |
|---|---|
| item `state: "dropped"` | the item was **given up**: it is no longer part of the plan. Drawn **struck through**, and in words (**Dropped**) beside its icon: never by the strike or the colour alone |
| item `note` | up to 200 characters (Unicode code points), plain text, drawn under the label (an empty note is no note) |

The other limits stand: 1 to 50 items, a label of at most 200 characters, a title of at most 120.

**How progress is counted.** A dropped item is **in neither number**: `done` is the count of items whose state is `done`, `total` is the
count of items whose state is not `dropped`, and the words are `<done> of <total> done` (`2 of 3 done` for two done, one doing and two
dropped). A `failed` item is counted in the total and is not done. When every item is dropped the words are `0 of 0 done` and the bar is
not drawn. The bar is a `progressbar` whose value text is the words. A state is always said in words beside its icon.

Vectors (`checklists`: the `items` of a Checklist, its `progress` as `[done, total]`, or `null` when the schema refuses it, and the
`words`; the block holds **16 cases**):
