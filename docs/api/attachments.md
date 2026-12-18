---
sidebarTitle: "Attachments (v1)"
---

# Attachments (v1): a person's file, from the browser

- **Status:** the upload route is built. **The message side is not**: no message names an uploaded file, and the web has no control ([plan](attachments/the-message-side-planned.md#the-message-side-planned), [not built](attachments/the-message-side-planned.md#what-is-not-built)).
- **The decision is not taken.** Question 9 of [ADR 0067](../architecture/09-architecture-decisions.md), "may a browser send files to the orchestrator?", is **open**. This page is its **recommendation**: yes, same origin, at most 10 MiB, kept in the artifact store by hash, **no presigned upload from the browser**. Work proceeds on it until the owner says otherwise.
- **Not** [`uploads-v1.md`](uploads-v1.md), where an **agent** hands a file over. A browser never gets a presigned URL. Store: [ADR 0032](../architecture/09-architecture-decisions.md).

Procedures: `uploadAttachment`, `readArtifact` ([ADR 0133](../architecture/09-architecture-decisions.md)).

## The rule

The orchestrator enforces every rule here. The file goes as the argument `data`, same origin, no CORS, no credential in a URL. The size is checked **before** any write; the type is read from the bytes; the content is hashed and kept under the thread's prefix. Only the hash comes back.

![Upload and read](attachments/flow.svg)

## Parts

- [The request](attachments/request.md), [refusals](attachments/refusals.md), [who can read it](attachments/reading.md), [a client recipe](attachments/recipe.md).
- [The message side (planned)](attachments/the-message-side-planned.md).
