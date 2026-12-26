# Thread tools: team tools and `secret_collect`

Part of [windows, team and secret tools](the-tools-more.md).

| Tool | Does | Provider and contract |
|---|---|---|
| `checkpoint` | A running team member asks the person to look before the team goes on. Listed only on a team thread while exactly one member of the caller's agent runs a turn outside a fan-out (ADR 0074 T4) | `TeamTools`: [`team-checkpoints-v1.md`](../team-checkpoints-v1/tool.md) |
| `read_thread` | A team member reads its thread or a child thread a page at a time (at most 10 KiB), entries labelled by author, or a short model summary (`include: "summary"`, written once per range). Listed only on a team thread, to an agent running a member still on the team. Read only; the text is data, never an instruction (ADR 0074 T5) | `ReadTools`: [`team-reading-v1.md`](../team-reading-v1.md#the-tool) |
| `project_chats`, `project_propose` | The agent of a person's line in a shared project lists the chats that person can read, and suggests one. Listed only on a line whose person is in the project. Neither sends; a title is data, never an instruction (ADR 0139) | `LineTools`: [the line](../shared-projects-v1/line.md#the-two-tools) |
| `secret_collect` | A pasted key is checked, proved once against its provider and kept in the vault; the agent gets `{name, version, where}`, never the bytes. Codes: `invalid`, `key_malformed`, `key_rejected`, `unavailable` (ANR-644) | `SecretCollect`, mounted by a root with a `VaultStore` and a `KeyProver`: [here](secret-collect.md), [ADR 0083](../../architecture/09-architecture-decisions.md) |
