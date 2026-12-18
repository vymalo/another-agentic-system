# The numbers of catalog 9

The limits of version 8 stand. The web's tests (`page-ties.test.ts`) read these numbers and compare each with the code's constant or schema, so one cannot change alone.

A question's `show` member ([v1's rules](../../ui-catalog-v1/version-8/show-rules.md)):

| Member | Meaning |
|---|---|
| `show` | A list of **1 to 4** ids of components **of the same surface**, drawn **with the question**, in the order listed, after its words (`question`, `help`) and before its control |

| Limit | Value |
|---|---|
| Ids in the `show` of one question | 1 to 4 |
| Ids in the `show` of all the questions of one `Choices` | at most 8 |

**What may be shown, a closed list of seven components:** `Text`, `Image`, `Mermaid`, `Code`, `Cards`, `Callout` and `Chart`. None takes an answer, and none holds other components.

| Checklist item member | Meaning |
|---|---|
| item `note` | up to 200 characters (Unicode code points), plain text, drawn under the label (an empty note is no note) |

A surface the web draws is at most **64 KiB** of the operations written as JSON, 65,536 bytes of UTF-8, and **400 components** of the surface once applied, counting only the operations from its last `createSurface` ([a surface sent again](../../ui-catalog-v1/version-8/surface-again.md)).

A plan is announced politely after it has changed and been **quiet for 0.8 s**. The announcement comes at the latest **5 s** after the burst began. A plan that changes within **1 s** of the client first drawing it is still arriving, and nothing is said ([the plan](../../ui-catalog-v1/version-8/plan-announcer.md)).
