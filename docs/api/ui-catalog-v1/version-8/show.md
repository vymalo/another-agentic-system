# Version 8: a question that shows what it asks about

Version 8 ([ADR 0067](../../../architecture/09-architecture-decisions.md)) only adds: `Choices` questions may `show` components of their surface, and `Checklist` gains a state `dropped` and an item `note`. Two rules no schema can say are [a surface sent again](surface-again.md) and [the plan](plan.md). Without the additions the catalog is version 7's, digest for digest (a web test does it).

An agent uses these when the catalog is **version 8 or more** or its schemas list `show` or `dropped`.

## A question shows

A question of any `type` may carry `show`: a list of **1 to 4** ids of components **of the same surface**. Each id is a string of 1 to 256 characters. The components are drawn **with the question**, in the order listed, after its words (`question`, `help`) and before its control.

| Limit | Value |
|---|---|
| Ids in the `show` of one question | 1 to 4 |
| Ids in the `show` of all the questions of one `Choices` | at most 8 |

**What may be shown, a closed list of seven components:** `Text`, `Image`, `Mermaid`, `Code`, `Cards`, `Callout` and `Chart`. None takes an answer or sends an action (a `Cards` link, a `Code` **Copy** and a `Mermaid` or `Chart` disclosure only open, copy or show). **None holds other components**, so a shown component never contains its question: no cycle rule is needed. A `Choices`, `Column`, `Stack`, `Tabs`, `Accordion` and every other component is refused, and so is anything a person can act on. A client refuses a name not on *its* list; a later version may lengthen it.
