# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (7 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

1. each component against its own schema and its own rules, in the order of the surface: for a `Choices` the rules of one form that JSON Schema
   cannot say (an id twice in one question, one id shown by two questions of one form, **more than 8** in the form: `schema`); for an `Image`
   its file (`artifact`);
2. the plan rule (`action`);
3. what the forms of the whole surface show: an id shown by two forms, an id that names a component **not on the list** (`schema`);
4. the walk from `root`: a shown component that is also placed (`expansion`);
5. `pending`, last.

So a plan whose `Choices` shows a `Table` is `action` (step 2 comes before step 3), nine ids shown with one of them not yet in the surface is
`schema` (step 1 before step 5), and a `Choices` that shows itself is `schema` (step 3 before step 4). The vectors each break one rule, or
two, as they say.
