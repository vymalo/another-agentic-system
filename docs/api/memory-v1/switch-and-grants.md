# Memory: the switch and the grants

Part of [A person's memory (v1)](../memory-v1.md).

An agent gets a memory tool only when two things hold:

1. **The person's grant, per agent**: `GET`/`PUT /api/me/memory-settings`. Per agent id, `read` (may read notes) and `write` (may save and forget). **Both `false` by default.** A grant is a row, not an event.
2. **The thread's switch**: per conversation, set by its owner with `PUT /api/threads/{threadId}/memory`. A change is the event `memory_switched`, `{on}`. It makes memory a decision about *this* conversation, not a global state of the account.

![Who can call a memory tool](switch.svg)

A tool is listed in `tools/list` **only** when all three hold. The caller is the thread's **main caller**. The thread's switch is `on`. The agent holds the grant for that tool: `memory_read` needs `read`; `memory_save` and `memory_forget` need `write`. A tool that is not listed is `unknown tool`, like any unlisted name.

Both are read again for each call, so turning either one off stops the next call.

## Where the switch starts

| Thread | Starts |
|---|---|
| New, with an agent the person let read or write | **on** |
| New, with any other agent | off |
| A fork or an edit, same person and same agent | as its parent is now |
| A fork to another agent, or by another person | as a new thread |
| Imported, or made with an API key | off |

A thread that exists keeps its switch when a grant changes. When the settings cannot be read, the new thread starts with the switch off.

## Where memory is never on

An API key never turns the switch on (403). A key that writes threads could otherwise ask an agent for the notes.

Three kinds of thread have no memory, whatever their switch says: a temporary one, a helper's, and one that a repository event started. Turning it on there answers 422; turning it off always works.

A thread where somebody other than the owner wrote is `off` for each call too. Their words could make the agent say the person's notes, or save one of their own.

**No tool is listed to a child session** or an asked agent (`ask:<n>`). A helper never writes into the memory of the thread that spawned it ([ADR 0072](../../architecture/09-architecture-decisions.md)).
