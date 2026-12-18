# The checklist, version 8

`Checklist` ([structure](../components/structure.md)) gains:

| Member | Meaning |
|---|---|
| item `state: "dropped"` | the item was **given up** and is no longer part of the plan. Drawn **struck through** and in words (**Dropped**) beside its icon, never by strike or colour alone |
| item `note` | up to 200 characters (Unicode code points), plain text, drawn under the label (an empty note is no note) |

The other limits stand: 1 to 50 items, label at most 200, title at most 120.

**Progress.** A dropped item is **in neither number**: `done` counts items in state `done`, `total` counts items not `dropped`, and the words are `<done> of <total> done` (`2 of 3 done` for two done, one doing, two dropped). A `failed` item is in the total and not done. When every item is dropped the words are `0 of 0 done` and the bar is not drawn. The bar is a `progressbar` whose value text is the words.

Vectors (`checklists`: the `items` of a Checklist, its `progress` as `[done, total]` or `null` when the schema refuses it, and the `words`; the block holds **16 cases**):

The JSON is in [`checklists.json`](../../examples/ui-catalog/v1/checklists.json).
