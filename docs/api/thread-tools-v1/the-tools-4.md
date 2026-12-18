# A2A extension: thread tools (v1): The tools, part 4

Part 4 of [A2A extension: thread tools (v1): The tools](the-tools.md).

| Slice | Tools | Provider | Contract |
|---|---|---|---|
| built (windows slice 3, 2026-11-28), **on the fake adapter only** | `window_open`, `window_look`, `window_act`, `window_close`: a view onto a page the run produces, driven by the addressed agent. `main` only (an asked agent is offered none and a call by name is `not_main_caller`, before any adapter call). A refusal is a tool error whose text starts with a code (`not_main_caller`, `window_unknown`, `url_refused`, `too_many_windows`, `invalid`, `unavailable`). | windows (a provider, `WindowTools`, mounted by the binary only in a build with the Cargo feature `window-fake`) | [`windows-v1.md`](../windows-v1.md), [ADR 0092](../../architecture/09-architecture-decisions.md) |
| built (2026-12-13, ADR 0074 T4) | `checkpoint`: a running member of a team asks the person to look before the team goes on. `main` only; listed only on a team thread, while exactly one member of the caller's agent runs a turn outside a fan-out. | team (a provider, `TeamTools`) | [`team-checkpoints-v1.md`](../team-checkpoints-v1.md#the-tool) |

Next: [part 5](the-tools-5.md).
