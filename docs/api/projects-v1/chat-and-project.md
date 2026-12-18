# Projects: a chat and its project

Part of [Projects (v1)](../projects-v1.md).

A thread has no project, or one, fixed at its first message. The fixing follows a thread's fixed home ([ADR 0076](../../architecture/09-architecture-decisions.md), decision 6); a chat with no project stays possible (owner, row 23).

| Surface | What |
|---|---|
| The run that creates the thread | `forwardedProps["vymalo.project"]`, a project id. Read on every run: not a string of that form is 400 `bad_request`. Applied only when the run creates the thread |
| A run on a thread that has a project | Naming the same project is accepted (a redelivery); another is 409 `project_fixed`; none is accepted |
| A project the caller may not use | 404, as for an id that never existed |
| An archived project | 409 `project_archived`; nothing is created |
| The thread read back | `projectId`, read only, absent for none |
| The chat list | Filtered by `project=<id>` |

The last two are gaps of `chat.cstack`; the first is a new member of `forwardedProps`. This page adds none ([ADR 0093](../../architecture/09-architecture-decisions.md)).
