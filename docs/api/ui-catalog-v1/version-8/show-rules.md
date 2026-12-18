# Rules for what a question shows

Checked by the web's validator and by the agent before it asks. Each is a refusal of the **whole surface** (never half drawn) with the rule name of [the web's rules](../web/web-rules.md), except `pending`:

| Result | When |
|---|---|
| *pending* | an id of `show` is not a component of the surface **yet**: nothing is drawn and "The interface is not complete yet." is said until an `updateComponents` brings it. Judged **last**: a surface refused for any other reason is refused, complete or not |
| `schema` | a `show` names an id twice; **one id is shown by two questions** (of one `Choices` or two); one `Choices` shows more than 8; the component an id names is **not on the list** (a `Choices`, its own included, a container, a `Table`, a `Gallery`...); `show` is not a list of 1 to 4 strings |
| `schema` | the shown component breaks its own schema: **an `Image` with no `alt` is refused**, never drawn as decoration |
| `expansion` | the shown component is also placed in another way: **reached from `root`** by the `children` of a `Column`, `Stack` or other container, the `child` of a `Button` or card, an entry of `tabs` or `items`. Only what `root` reaches counts |
| `artifact` | a shown `Image` names a file the thread does not hold, or one that is not an image ([`Image`](../components/basics.md)) |
