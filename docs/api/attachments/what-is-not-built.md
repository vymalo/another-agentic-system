# Attachments: what is not built

Part of [attachments (v1)](../attachments.md).

- **The message side.** No file is attached to a message yet. The upload route stores a file and returns its hash, but no request member, event or log entry names it. An adapter can send a file as an agent part ([what is built](what-is-built.md)), but nothing gives it one. [The message side](the-message-side-planned.md) is the plan. Open item 5 comes before the pull request that sends a file.
- **A file nothing references stays in the store.** The orphan sweep of open question 46 is not built. An upload the person never sends is bytes with no reference, like an agent's unused upload.
- **No composer control and no second client.** The web uploads a file only for a `file` question, and the answer carries its id. The composer's attachment control and previews are not built, and the limit on a new thread's first message (decision 3) is not handled.
- **No `chat.cstack` entry.** The route is not a procedure of the schemas yet. Adding one goes through the API epic's process (ADR 0067, rule 2), not this page.
