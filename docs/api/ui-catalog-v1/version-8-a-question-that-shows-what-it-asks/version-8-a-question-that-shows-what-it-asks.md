# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (2 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

An agent uses these only when the thread's catalog is **version 8 or more**, or, the better test, when what it wants is in the schema it
was given: `show` among the properties of a question of `Choices`, `dropped` in the `state` of a `Checklist` item. A client that knows
only version 7 is never sent them ([versions](what-a-client-of-version-7-does.md#what-a-client-of-version-7-does)).

#### A question shows

A question of any `type` may carry one more member:

| Member | Meaning |
|---|---|
| `show` | A list of **1 to 4** ids (each a string of 1 to 256 characters) of components **of the same surface**, drawn **with the question**, in the order listed, after its words (`question`, `help`) and before its control |

| Limit | Value |
|---|---|
| Ids in the `show` of one question | 1 to 4 |
| Ids in the `show` of all the questions of one `Choices` | at most 8 |
