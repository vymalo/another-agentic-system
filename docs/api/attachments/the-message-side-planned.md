# Attachments: the message side (planned)

Part of [attachments (v1)](../attachments.md).

**The log keeps a message's files as `parts`, not `attachments` ([ADR 0128](../../architecture/09-architecture-decisions.md)).** A file part is `{kind: "file", sha256, size, mediaType, filename?}`. Where these pages say `attachments` for the log, read `parts`.

**Only [the transport](what-is-built.md) is built.** The rest is plan. It builds on ADRs [0032](../../architecture/09-architecture-decisions.md) (artifact store), [0058](../../architecture/09-architecture-decisions.md) (presigned `GET`), [0029](../../architecture/09-architecture-decisions.md) and [0043](../../architecture/09-architecture-decisions.md) (forks), and [0040](../../architecture/09-architecture-decisions.md) (share links).

- [Parts in the core and the adapters](parts.md)
- [The flow](flow.md)
- [What is built](what-is-built.md)
- [Decisions 1 and 2](decisions.md)
- [Decisions 3 and 4](decisions-3-4.md)
- [Open item 5](decision-5-open.md)
- [The request](request-check-log.md), [the check](the-check.md) and [the log](the-log.md)
- [What is not built](what-is-not-built.md)
