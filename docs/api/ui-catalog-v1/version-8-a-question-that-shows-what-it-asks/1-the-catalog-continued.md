# A2A extension: UI catalog (v1): Version 8: a question that shows what it asks about, and a plan (1 of 9)

[All parts](../version-8-a-question-that-shows-what-it-asks.md)

## 1. The catalog (continued)

### Version 8: a question that shows what it asks about, and a plan

*Requested by the owner, 2026-11-14, when asked which kinds of question an agent should be able to ask: "Images, graphs,... A2UI is
enabled by default so we might as well use it"; [ADR 0067](../../../architecture/09-architecture-decisions.md),
slices 9 and 10.* Version 7 gave the questions their kinds; version 8 lets a question **show** things, and makes `Checklist` able to
carry an agent's **plan**.

Version 8 only adds. It changes two components, `Choices` (a question may `show` components of its surface) and `Checklist` (a state
`dropped`, an item `note`), and it writes down two rules about a surface that no schema can say: what a client does when [a surface is
sent again](../a-surface-sent-again/1-the-catalog-continued.md#a-surface-sent-again), and [what a plan is](../the-plan/1-the-catalog-continued.md#the-plan). A surface of version 7 is valid and is drawn and answered as before:
take the additions of this section away and the catalog is version 7's, digest for digest (a test of the web does it).
