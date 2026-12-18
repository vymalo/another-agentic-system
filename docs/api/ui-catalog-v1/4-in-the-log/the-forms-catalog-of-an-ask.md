# A2A extension: UI catalog (v1): 4. In the log (9 of 16)

[All parts](../4-in-the-log.md)

### The forms catalog of an ask

*2026-10-17,
[ADR 0026](../../../architecture/09-architecture-decisions.md).*
An agent the addressed agent **asks** ([`thread-tools-v1.md`](../../thread-tools-v1/the-child-task.md#the-child-task)) is not sent the thread's
catalog but a **forms catalog** derived from it, so that it can draw a form, which ends the ask as the person's to answer, and
nothing else (nobody sees an asked agent's surfaces):

| Member | Value |
|---|---|
| `catalogId` | the thread's `catalogId` with `/forms` appended (a trailing slash is not doubled): an https URL under the screen's own id, never fetched |
| `version` | the thread's `version`, unchanged: an agent reads from it what a `Choices` may hold (titles, typed questions, [version 5](../1-the-catalog/version-5-questions-with-a-title-a-descripti.md#version-5-questions-with-a-title-a-description-and-typed-options), and the kinds of [version 7](../version-7-more-kinds-of-question/1-the-catalog-continued.md#version-7-more-kinds-of-question)) |
