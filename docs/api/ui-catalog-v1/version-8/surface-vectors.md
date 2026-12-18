# Vectors for a surface sent again

Rule 2 (`restarts`: one activity's operations and the index of the first alive one; the block holds **6 cases**):

The JSON is in [`restarts.json`](../../examples/ui-catalog/v1/restarts.json).

Rules 3 and 4 (`copies`: copies of surfaces in transcript order, each in a message of its own; `{"person": true}` is a person's message. `key` is a copy's activity key, `marker` the operations it holds, `deleted` that they delete the surface. `result` has one entry per copy. `draws:<marker>` is its content and `older` is rule 3's line. `older-plan:<marker>` is an earlier drawing of a plan showing that copy under its line. `nothing` is a later copy of a drawing. `gone` is a drawing of a deleted surface. `pinned` is the pinned plan's marker, `null` with none. The first eight cases predate stretches and are unchanged.; the block holds **17 cases**):

The JSON is in [`copies.json`](../../examples/ui-catalog/v1/copies.json).
