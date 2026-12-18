# Memory: the switch and the grants

Part of [A person's memory (v1)](../memory-v1.md).

An agent gets a memory tool only when two things hold:

1. **The person's grant, per agent**: `GET`/`PUT /api/me/memory-settings`. Per agent id, `read` (may read notes) and `write` (may save and forget). **Both `false` by default.** A change is the additive event `memory_switched`, so settings replay like everything else.
2. **The thread's switch**: per conversation, `off` by default, set by the person. It makes memory a decision about *this* conversation, not a global state of the account.

![Who can call a memory tool](switch.svg)

A tool is listed in `tools/list` **only** when all three hold. The caller is the thread's **main caller**. The thread's switch is `on`. The agent holds the grant for that tool: `memory_read` needs `read`; `memory_save` and `memory_forget` need `write`. A tool that is not listed is `unknown tool`, like any unlisted name.

**No tool is listed to a child session** or an asked agent (`ask:<n>`). A helper never writes into the memory of the thread that spawned it ([ADR 0072](../../architecture/09-architecture-decisions.md)).
