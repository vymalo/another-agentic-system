# 8. What the web does with a surface

v1's [rules](../../ui-catalog-v1/web/web-rules.md), with A2UI v1.0 underneath.

1. The surface's catalog is its `createSurface.catalogId`. A2UI v1.0 makes it optional (a component then names its catalog with `@catalogId`). A surface that mixes catalogs is [out of scope](out-of-scope.md). **A `createSurface` that names no `catalogId` is refused, rule `catalog`.** This app draws one catalog per surface. It cannot check one that names none. v1's reading of no id as the basic catalog is gone.
2. **Ours.** Every component is a key of the web's catalog. Each instance is validated against its schema and v1's rules (uniqueness, URLs, files of the thread, the rules JSON Schema cannot say, plans).
3. **Ours, but the component is not known here**, and the thread's version is higher than the web's: the placeholder "This part of the answer needs a newer version of the app", with a reload button.
4. **The basic catalog id** `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`: the basic vocabulary the web draws; our components are refused there.
5. **Any other `catalogId`:** refused, rule `catalog`.
6. **A schema violation:** refused, rule `schema`, naming the component's id and the first error path.
