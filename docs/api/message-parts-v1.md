---
sidebarTitle: "Message parts (v1)"
---

# Message parts (v1): data and files on a run

- **Status:** ⚠️ partial · built and tested against the in-process fake agent. `chat.parts` is **on by default**; a deployment that sets it to `false` refuses a part. No `dev/` scenario has run it against the pinned real agent image.
- **Covers:** how a client puts small JSON data and uploaded files into a message on the run route, and learns which agents take them.
- **Decided in:** [ADR 0128](../architecture/09-architecture-decisions.md), amended. MUST, SHOULD and MAY: RFC 2119.

A person may attach a small piece of JSON, or a file, to a message. A file is **uploaded first** ([`files.md`](files.md)) and **named by its id**. The run never carries bytes, and an answer never holds a link.

## Parts

- [The members](message-parts-v1/members.md).
- [The setting and what an agent takes](message-parts-v1/setting-and-agents.md).
- [What the message shows](message-parts-v1/shown.md).
- [Refusals](message-parts-v1/refusals.md).
- See also [`files.md`](files.md), [`file-refs-v1.md`](file-refs-v1.md) (what the agent is sent), [`agui.md`](agui.md).
