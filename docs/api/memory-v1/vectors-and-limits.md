# Memory: vectors and limits

Part of [A person's memory (v1)](../memory-v1.md).

## Vectors

`docs/api/examples/memory/` holds the cases the Rust core and the web's mock server both pass.

| File | What it pins |
|---|---|
| [`tools.json`](../examples/memory/tools.json) | The switch and grants: on, the save is stored at once; off, `memory_off`; no grant, `no_grant`; a child caller, `not_main_caller`; the bounds. |
| [`isolation.json`](../examples/memory/isolation.json) | Person B never reads, forgets or counts person A's notes; an unknown id answers `forgotten: false`. |
| [`settings.json`](../examples/memory/settings.json) | Every grant defaults to `false`; a settings round trip; a change is the `memory_switched` event. |

## What this is not

- **Not a knowledge base.** 200 notes of 1 KiB; more is a file or a prompt.
- **Not shared.** A note is one person's: no team memory, nothing across people.
- **Not a thread artifact.** It does not travel with a thread, fork or export, and is erased with the account.
- **Not context.** Nothing is prepended to a message; an agent must call `memory_read`.
- **Not approval-gated.** A person who does not want an agent to write does not enable it. Three things protect them: the switch, the visible step of every call, and their own page (M2 gives the web page).
