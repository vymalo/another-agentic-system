# A2A extensions: how they all work

Part of [the extension index](../extensions.md).

![The flow every extension follows](flow.svg)

The orchestrator uses an extension only for an exact URI with well-formed params, and only when the person's roles allow it.

An extension that carries a **choice** of the person (the tiers, the model) is **never silently dropped**: when the card no longer honours it at the send, the job fails and nothing is sent. An extension that carries a **hint** (`locale/v1`) is the opposite: an agent that does not list it, or lists it badly, gets the plain message, because a hint that cannot be delivered is dropped and is never a reason to hold a person's words back.
