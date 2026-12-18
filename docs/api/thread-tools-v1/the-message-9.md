# A2A extension: thread tools (v1): The message, part 9

Part 9 of [A2A extension: thread tools (v1): The message](the-message.md).

| Member | Meaning |
|---|---|
| `said` | The `text` of every `user_message` of the thread that is a person's, **oldest first, as written**: no fork preamble, no rewriting. Whitespace-only texts are skipped. Credential-shaped text is redacted as a step's text is (`redact_text`, [ADR 0030](../../architecture/09-architecture-decisions.md)): a pasted token never travels to an asked agent, a repository name or URL survives. Each entry is then cut to its first 4096 bytes (`MAX_PERSON_SAID_ENTRY_BYTES`, the same number as a fork's history entry), on a character boundary. |
| `omitted` | How many of the **oldest** texts were left out whole so that the entries together stay within 64 KiB (`MAX_PERSON_SAID_BYTES`). Present only when above 0. |

Next: [part 10](the-message-10.md).
