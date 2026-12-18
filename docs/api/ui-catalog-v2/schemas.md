# UI catalog v2: schemas and instances

The rules of the [document](document.md) that are v1's:

- Every component schema is self-contained JSON Schema 2020-12: no `$ref`, `$dynamicRef`, `$id`, `$anchor` or `$schema`. Keys are ASCII. Numbers are integers (`maxLength: 120`, never `1.5`).
- Each schema validates the whole instance `{id, component, …}`: `properties.component.const` equals the component's key, and `additionalProperties` is `false`.
- Values are **literals**: no data bindings or function calls, so an instance carries no `@path`, `@call`, `@catalogId`, `@accessibility` or `@metadata`. The schema refuses what it does not list.
- Every schema writes out `id` (1 to 256 characters) and `component` (the constant) and, **only in the schemas that list it**, `weight` (A2UI's layout hint): it is in `Text`, `Column`, `Choices`, `Cards`, `Mermaid`, `Image` and `Stack` and in no other component, so a `Checklist`, a `Timeline`, a `Table` refuse it as they refuse any unlisted member.
- A length is counted in **Unicode code points**, not UTF-16 units or bytes. The sizes of a surface are those of [section 8](8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface).
