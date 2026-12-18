# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (5 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

##### Rules for what a question shows

Checked by the web's validator and by the agent before it asks. Each is a refusal of the **whole surface** (never half drawn), with the
rule name of [section 8](../4-in-the-log/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface), except the first:

| Result | When |
|---|---|
| *pending* | an id of `show` is not a component of the surface **yet**: as a child that has not been sent, the surface is not complete, nothing is drawn and "The interface is not complete yet." is said, until an `updateComponents` brings it. Judged **last**: a surface that is refused for any other reason is refused, whether or not it is also incomplete |
| `schema` | the `show` of a question names an id twice; **one id is shown by two questions** (of one `Choices` or of two); one `Choices` shows more than 8 in all; the component an id names is **not on the list** above (a `Choices`, its own included, a container, a `Table`, a `Gallery`...); `show` is not a list of 1 to 4 strings |
| `schema` | the shown component breaks its own schema: **an `Image` with no `alt` is refused**, never drawn as decoration |
