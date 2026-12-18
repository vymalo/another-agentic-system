# A2A extension: UI catalog (v1): Version 7: more kinds of question (1 of 12)

[All parts](../version-7-more-kinds-of-question.md)

## 1. The catalog (continued)

### Version 7: more kinds of question

Version 7 changes `Choices` only, and only by adding: a Choices of version 2 to 6 is valid and is drawn and answered as
before. It adds five **kinds** of question, five more values of a question's `type`: a yes or no (`confirm`), a number
(`number`), a point on a short scale (`scale`), a calendar day (`date`) and a list to put in order (`rank`). The
questions of the other six types are not touched. The schema of the whole `Choices`, which this version moves here
because it is the one that holds every kind, is [at the end of this section](../the-choices-schema-as-the-catalog-holds-it/1-the-catalog-continued.md#the-choices-schema-as-the-catalog-holds-it).

An agent asks with these kinds only when the thread's catalog is **version 7 or more**, or, the better test, when the
`type` it wants is in the `enum` of the `Choices` schema it was given. How it learns that, and what both sides do
when it is not so, is [Versions and degradation](../1-the-catalog-continued/versions-and-degradation.md#versions-and-degradation).
