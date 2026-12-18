# A2A extension: UI catalog (v1): Version 6: code and files (4 of 7)

[All parts](../version-6-code-and-files.md)

The contract of the five components, as the catalog holds it (`catalog/catalog.json`; a test keeps them equal):

The JSON is in [`version-6-code-and-files.json`](../../examples/ui-catalog/v1/version-6-code-and-files.json).

### Version 6: structure and status

Group 2 of version 6 is `Stack`, `Tabs`, `Accordion`, `Callout`, `Checklist` and `Timeline`. `Stack` lays its children out in
a row (the default) or one under another (`direction`); a row wraps on a narrow screen unless `wrap` is `false`, so a phone never
scrolls the page sideways. Use it instead of `Column` for a row. `Tabs` and `Accordion` hold other
components of the surface: their children are ids, walked like any reference (a child that is not in the surface yet
makes it pending; a child that holds its own parent is a cycle, rule `cycle`) and drawn in order. None sends anything.
A state is always said in words beside its icon.
