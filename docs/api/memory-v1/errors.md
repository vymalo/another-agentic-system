# Memory: errors and logs

Part of [A person's memory (v1)](../memory-v1.md).

## Which error wins

The first that applies is the answer.

| Code | When |
|---|---|
| `memory_off` | The thread's switch is `off`, or [counts as off](switch-and-grants.md#where-memory-is-never-on). No note is read, so a call never leaks whether notes exist. |
| `no_grant` | The thread is `on` but the agent lacks the grant for this tool. |
| `not_main_caller` | The caller is a child session or an asked agent. |
| `too_long` | `memory_save` over `MAX_NOTE_BYTES`. The error names the bound, never echoes the text. |
| `too_many` | `memory_save` when the person holds `MAX_NOTES`. |
| `invalid` | A wrongly typed member, or `query` over `MAX_QUERY_BYTES`. |

An agent the person never gave or refused a grant has no memory tool at all: a call is an unknown tool, and makes no step. Every other refusal is a failed step.

An unreachable store has no code: the answer says that memory cannot be reached now.

`not_main_caller` and `no_grant` exist for a client that called a tool from a surface where it was briefly listed. They must not differ in what they reveal.

## What the server logs

- The **call and its outcome** as a step of the thread: name, input, output, cut and redacted as any step ([ADR 0030](../../architecture/09-architecture-decisions.md)). Only the owner's own log has the input and output. A fork, an export and a reader of a shared thread get the step without them.
- **Never** a note's text in any other log line, error or metrics label. A note is the person's words.
- The event `memory_switched` records the thread's switch, and `memory_noted` the id of a note an agent saved or forgot. A note is a row, not an event.
