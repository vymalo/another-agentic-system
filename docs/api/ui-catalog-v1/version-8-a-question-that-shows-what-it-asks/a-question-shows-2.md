# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (3 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

**What may be shown, a closed list of seven components:** `Text`, `Image`, `Mermaid`, `Code`, `Cards`, `Callout` and `Chart`. Each draws
something to look at; none takes an answer or sends an action to the agent (a `Cards` link, a `Code` **Copy** button and a `Mermaid` or `Chart`
disclosure are controls the person may use, and they only open, copy or show); **none holds other components**, so a shown component can never contain the
question that shows it (this is why no cycle rule is needed). A `Choices` (the question's own or another), a `Column`, a `Stack`,
`Tabs`, `Accordion` and every other component is refused, and so is anything a person can act on. A later version may lengthen the
list (a version that does, says so in the schema's own description); a client refuses a name that is not on *its* list (the rules below).

The components keep their own schemas and their own rules: a shown `Image` is an `Image` (`artifact`, `alt` required), a shown `Chart`
a `Chart`, and so on. A shown `Code`, `Chart` or `Image` is also one of the heavy components of [version 6](../version-6-code-and-files/1-the-catalog-continued.md#version-6-code-and-files):
it is drawn once, and that one place is its question.
