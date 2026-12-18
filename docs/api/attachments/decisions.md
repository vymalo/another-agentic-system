# Attachments: decisions 1 and 2

Part of [attachments (v1)](../attachments.md).

Recorded 2026-11-28. See also [decisions 3 and 4](decisions-3-4.md) and [open item 5](decision-5-open.md).

## 1. How an agent fetches a file

- **Question:** how does the agent, which has no login of the person's, get the bytes?
- **Decision:** by a signed link the dispatcher mints when it sends (`presign_get`, ADR 0058). The log and outbox keep only the hash and the file's details, never the URL. If the store cannot sign a link, a message with attachments is refused `422` before anything is written.
- **Reason:** the link is a credential while it lives, so it is made as late as possible and kept nowhere. The log keeps a reference (ADR 0032, decision 1). A message that could never be delivered is not written.
- **Rules out:** a new signed-link route that also works with the directory store. It adds a way in without a login and needs its own ADR and security review.

A deployment can accept the upload and refuse the message. Only a store that can presign (`can_presign`: today S3 with `artifacts.s3.publicEndpoint` set, [`config.md`](../config.md)) can sign. Signing does not depend on `artifacts.s3.downloads: redirect`. The agent must reach the host the link names.

Continues in [decision 2](decision-2.md).
