# A2A extension: UI catalog (v1): A surface sent again (6 of 8)

[All parts](../a-surface-sent-again.md)

5. **A form and a plan never meet.** A surface that holds a `Choices` is not a plan (it is refused if its id says it is, rule `action`),
   so rule 4 never touches a form. A form sent again under its id follows rule 3. **A re-ask is a new surface with a new `surfaceId`**, as
   [version 7](../receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer) says; an agent never relies on rules 3 and 5 to ask again.

Vectors for rule 2 (`restarts`: the operations of one activity and the index of the first operation that is alive; the block holds
**6 cases**):

The JSON is in [`restarts.json`](../../examples/ui-catalog/v1/restarts.json).
