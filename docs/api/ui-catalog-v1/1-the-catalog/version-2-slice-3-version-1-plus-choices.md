# A2A extension: UI catalog (v1): 1. The catalog (4 of 13)

[All parts](../1-the-catalog.md)

### Version 2 (slice 3): version 1 plus Choices

Choices asks the person up to 8 questions at once, each with 2 to 8 options (radio buttons, or checkboxes when
`multiple`). One submit sends **one** action; its answer shape is in [Choices answers](../4-in-the-log/choices-answers.md#choices-answers). Its schema
is written once, in [version 7](../the-choices-schema-as-the-catalog-holds-it/1-the-catalog-continued.md#the-choices-schema-as-the-catalog-holds-it), which only adds
to it: every Choices of version 2 is a Choices of version 7 and reads and answers as it did.

Two rules JSON Schema cannot say are checked by the web's validator and by the agent: question ids are unique in a
Choices, and option values are unique within a question.
