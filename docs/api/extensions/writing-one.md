# A2A extensions: writing one

Part of [the extension index](../extensions.md).

A page of `docs/api/` named `<name>-v1.md` holds, in order:

1. The URI. Then one `- **Status:**` line before the first section, starting with the index's icon and word, then ` · `, the date and whose words. Then where it was decided, who defines it and who uses it.
2. The purpose and who does what, with a figure of the interaction.
3. The card, the activation, the message.
4. What the orchestrator checks and what it only passes; the security notes; what the build changes; what a build is tested for.
5. *Verified* and *unverified* facts, each with its date and source.

Then add its row to a table page of [the index](../extensions.md#the-table) and to [`README.md`](../README.md), and decide it in an ADR (`write-adr`). When an adam agent supports it, say so in adam-rs's skill `adam-a2a-extensions` (vendored here, updated through the skills CLI, never by hand). Keep every page at 400 tokens or fewer; split by topic.
