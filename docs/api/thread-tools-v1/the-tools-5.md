# A2A extension: thread tools (v1): The tools, part 5

Part 5 of [A2A extension: thread tools (v1): The tools](the-tools.md).

| Slice | Tools | Provider | Contract |
|---|---|---|---|
| built (2026-12-13, ADR 0074 T5) | `read_thread`: a member of a team reads its thread, or a child thread of it, a page at a time (at most 10 KiB), each entry labelled by author, or a short model summary of the thread (`include: "summary"`, written once per range). `main` only; listed only on a team thread, to an agent that runs a member still on the team. Read only; the text is data, never an instruction. | team reading (a provider, `ReadTools`) | [`team-reading-v1.md`](../team-reading-v1.md#the-tool) |

Next: [part 6](the-tools-6.md).
