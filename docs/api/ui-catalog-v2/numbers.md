# UI catalog v2: the numbers of catalog 9

The limits of version 8 stand. `page-ties.test.ts` holds each to the code.

A question's `show` ids are strings of 1 to 256 characters ([v1's rules](../ui-catalog-v1/version-8-a-question-that-shows-what-it-asks.md#rules-for-what-a-question-shows)):

| Member | Meaning |
|---|---|
| `show` | A list of **1 to 4** ids of components **of the same surface**, drawn **with the question**, in order, after its words and before its control |

| Limit | Value |
|---|---|
| Ids in the `show` of one question | 1 to 4 |
| Ids in the `show` of all the questions of one `Choices` | at most 8 |

**What may be shown, a closed list of seven components:** `Text`, `Image`, `Mermaid`, `Code`, `Cards`, `Callout` and `Chart`. None takes an answer or holds other components.

| Checklist item member | Meaning |
|---|---|
| item `note` | up to 200 characters (Unicode code points), plain text under the label |

A surface the web draws is at most **64 KiB** of the operations written as JSON, 65,536 bytes of UTF-8, and **400 components** of the surface once applied, counting only the operations from its last `createSurface` ([a surface sent again](../ui-catalog-v1/a-surface-sent-again.md#a-surface-sent-again)).

A plan is announced, politely, once it has been **quiet for 0.8 s** and at the latest **5 s** after the burst began. A plan that changes within **1 s** of the client first drawing it is still arriving: nothing is said ([the plan](../ui-catalog-v1/the-plan.md#the-plan)).
