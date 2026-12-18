# Which rule decides when several fail

When several rules fail, the first step of this order decides:

1. each component against its own schema and rules, in the surface's order. For a `Choices` these are the form rules (`schema`): an id twice in one question, one id shown by two questions, **more than 8**. For an `Image` it is its file (`artifact`);
2. the plan rule (`action`);
3. what the forms of the whole surface show: an id shown by two forms, an id not on the list (`schema`);
4. the walk from `root`: a shown component also placed (`expansion`);
5. `pending`, last.

So a plan whose `Choices` shows a `Table` is `action` (2 before 3). Nine ids with one not yet in the surface is `schema` (1 before 5). A `Choices` that shows itself is `schema` (3 before 4).
