# Vectors for what a surface may be and hold, and the tests of the page

Vectors (`v8-surfaces`: `files`, the files the thread holds, each with its `sha256` and whether its `kind` is an `image`. `cases` are surfaces with their `components`. The operations are one `createSurface` for the `surfaceId` (`s1` unless the case says) and one `updateComponents` with these components. `catalog` is this catalog when absent, `basic` for the A2UI basic catalog `https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json`. `operationsAfter` follow. `result` is `drawn`, `pending`, `deleted` or `refused:<rule>`. `noCreate` says the operations are `operationsAfter` alone.; the block holds **46 cases**). The catalog is version 8's and the thread's version is 8:

The block `v8-surfaces` is a file of its own, because it is too long for a page: [`examples/ui-catalog/v8-surfaces.json`](../../examples/ui-catalog/v8-surfaces.json).
