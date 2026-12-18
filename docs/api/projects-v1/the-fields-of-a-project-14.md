# Projects (v1): The fields of a project: The chat and its project

Part 14 of [Projects (v1): The fields of a project](the-fields-of-a-project.md).

## The chat and its project

A thread has **no project, or one, fixed at its first message** (the owner's row 23 keeps a chat with no project possible; that the project is fixed at the first message follows a thread's fixed home, [ADR 0076](../../architecture/09-architecture-decisions.md) decision 6, and is the design's rule, not a separate answer).

| Surface | What |
|---|---|
| the run that creates the thread | `forwardedProps["vymalo.project"]`: a project id. Read on every run: a member that is not a string of that form is a 400 `bad_request`. Applied only when the run **creates** the thread |
| a run on a thread that has a project | naming the **same** project is accepted (a redelivery); naming **another** is 409 `project_fixed`; naming none is accepted |
| the project is not the caller's to use | 404, the same as for an id that never existed |
| the project is archived | 409 `project_archived`, and nothing is created |
| the thread read back | `projectId` (read only, absent for a chat with no project) |
| the chat list | filtered by `project=<id>` |

Next: [part 15](the-fields-of-a-project-15.md).
