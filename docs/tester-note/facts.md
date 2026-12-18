# The facts behind the tester note

Part of the [tester note](../tester-note.md).

| Question | Answer | Status |
|---|---|---|
| Who reads a person's threads? | Only their owner, an administrator included, unless shared by link (ADR 0039, 0040). | built, proven on mocks |
| What does deleting do? | Erases the thread, events and files from the live system and ends its share link, at once (ADR 0043). | built, proven on mocks |
| Are there backups? | **Only when the owner turns them on** (`backup.enabled`, off by default). Until then the live database is the only copy. | by the chart's render |
| What do they hold? | The whole database: events (text, step inputs and outputs), share links, people's tool-server definitions. WAL as written, a base backup daily, to S3. | chart design; not run |
| Encrypted? | Not by this system. Stored credentials are sealed (AES-256-GCM, ADR 0046), their key is in the AWS secret. Bucket settings are the owner's. | *unverified*: no bucket yet |
| Backups off later? | Archiving and the expiry sweep stop: **what is in the bucket stays until someone deletes it.** | *unverified* |
| An erasure request? | The operator erases the person's threads from the live database; "gone from every backup within about 30 days". | the owner confirms |
| What else keeps a conversation? | The agent's own store (A2A has no task deletion, *unverified*), the model provider (open question 45), and in an `agent-local` build adam's journal (ADR 0043). | as ADR 0043 |

A backup cannot be edited: data leaves when its backup expires. [How long exactly](retention.md).
