# A2A extension: uploads (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/uploads/v1`
- **Status:** ⚠️ partial · the orchestrator's side is built ([what is built and what is not](uploads-v1/status.md)).
- **Decided in:** [ADR 0058](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md). **Needs** the S3 store with a public files host.
- **Defined by:** the orchestrator. **Used by:** agents that make files larger than a message can carry. [All extensions](extensions.md).

## Purpose

A file reaches a thread as an A2A artifact holding the bytes (`raw`, base64), at most `artifacts.maxFileBytes` (10 MiB, [ADR 0032](../architecture/09-architecture-decisions.md)). A 30 MB report does not fit, and should not cross the message, the agent's journal and the worker's memory.

So the agent asks for **one presigned `PUT`**, sends the bytes straight to the bucket and hands back a reference. It never holds a store credential, and the orchestrator never receives the bytes. Without the extension, or with a store that cannot presign, `raw` stays.

## More

- [Who does what](uploads-v1/roles.md)
- [The card](uploads-v1/card.md), [activation and the slot](uploads-v1/activation.md)
- [`request_upload`](uploads-v1/request-upload.md), [as built](uploads-v1/as-built.md), [errors](uploads-v1/errors.md)
- [Artifact, limits, security](uploads-v1/4-the-artifact-that-names-the-upload.md#4-the-artifact-that-names-the-upload)
- [Downloads](uploads-v1/downloads-a1.md), [verification](uploads-v1/verified-and-unverified.md)
