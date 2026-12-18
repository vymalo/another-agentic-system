# 1. The document: component schemas

- Every component schema is self-contained JSON Schema 2020-12: no `$ref`, `$dynamicRef`, `$id`, `$anchor` or `$schema`. Keys are ASCII; numbers are integers (`maxLength: 120`, never `1.5`).
- Each schema validates the whole instance `{id, component, …}`: `properties.component.const` equals the component's key and `additionalProperties` is `false`.
- Values are **literals**: no data bindings or function calls, so no `@path` or `@call`; and since schemas list no `@` member, no `@catalogId`, `@accessibility` or `@metadata` either.
- Every schema writes out `id` (a string of 1 to 256 characters) and `component` (the constant), and, **only in the schemas that list it**, `weight` (a number, A2UI's layout hint): it is in `Text`, `Column`, `Choices`, `Cards`, `Mermaid`, `Image` and `Stack` and in no other component, so a `Checklist`, a `Timeline`, a `Table`... refuse it as they refuse any member nobody has.
- A length counts **Unicode code points**, not UTF-16 units or bytes. The sizes of a surface are in [the numbers](numbers.md).
