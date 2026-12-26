# A person's memory (v1)

A person's memory is short notes about them, such as *"I deploy with Helm"*. The person, or an agent they enabled, writes them. An agent reads them only when it asks. Memory is **off until the person turns it on**, **one switch per agent**. A note saved while it is on is **stored at once**, with no approval step ([ADR 0091](../architecture/09-architecture-decisions.md)).

Memory is **tools, not context**: no note goes into a prompt. An agent reaches one through three tools of [`thread-tools/v1`](thread-tools-v1.md), each call a step of the thread.

**Status:** accepted. Built: the store, the erase with the account, slice M1 (the person's own notes and settings) and slice M2 (the three tools, the thread's switch). All of it is off unless the deployment writes the `memory` section. Not built: the web page. An outside agent can read the notes and the lessons with [an API key the person made for it](api-keys.md#memory).

## Constants

| Name | Value | Why |
|---|---|---|
| `MAX_NOTE_BYTES` | 1024 | A longer text is a file ([ADR 0032](../architecture/09-architecture-decisions.md)) or a [prompt](prompts-v1.md). |
| `MAX_NOTES` | 200 | A handful of facts, not a document store. A save over it is refused, never an eviction. |
| `MAX_READ_NOTES` | 50 | One `memory_read`, newest first. |
| `MAX_QUERY_BYTES` | 128 | A word or short phrase, a case-insensitive substring of the note. |

## Parts

- [The switch and the grants](memory-v1/switch-and-grants.md).
- [The three tools](memory-v1/tools.md) and [their errors and logs](memory-v1/errors.md).
- [The routes](memory-v1/routes.md) and [what they do](memory-v1/m1.md).
- [Where agents learn](memory-v1/learning.md): the person's switches, and how an agent hears of them.
- [What agents learned](memory-v1/lessons.md): the lessons agents keep themselves, read and deleted by the person.
- [Vectors and limits](memory-v1/vectors-and-limits.md).
