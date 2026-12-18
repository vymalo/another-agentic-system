# Attachments: decision 4, share links and forks

Part of [attachments (v1)](../attachments.md).

## 4. Share links and forks

- **Question:** who else can open a person's attachment?
- **Decision:** a reader of a share link cannot, because attachments are the owner's alone for now. A fork always copies them.
- **Reason:** widening who can read a file is an explicit choice by the owner, not a side effect of a message. A fork is a new thread of the person who forks, and a file's key holds the thread that is read (ADR 0043, decision 8).
- **Rules out:** serving an attachment through either link route because a user message names it. Also a fork whose copied messages name files it cannot open.

A link route decides by hash. It serves a file that an `artifact` event of the thread names. If an agent hands over the same bytes a person attached, the two share one hash and one key. Today's rule then serves that file through the link as the agent's.
