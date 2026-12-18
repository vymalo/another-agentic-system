# A2A extension: locale (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/locale/v1`
- **Status:** ✅ built · built on every side. The orchestrator checks the tag. The web sends the tag the page is drawn in. adam lists the extension whenever `DEFAULT_LOCALE` is set. The owner's rule: the agent answers in the interface's language by default, then the person's.
- **Decided in:** [ADR 0085](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** the orchestrator. **Used by:** agents that write in more than one language.

## Purpose

A person reads the interface in one language and writes to an agent in any other. The agent only ever saw the second. So the client sends the first: **the BCP 47 tag of the interface**, once per message.

It is a **hint**, and the whole contract follows from that word. The agent may ignore it, and says so in words if it cannot write the language. It is never enforced, never a reason to hold a message back, never a permission. An agent whose card does not list it gets the plain message; a client that does not know it sends nothing.

The person's own words win over the screen: someone who writes German in a French interface is asking for German.

## Parts

- [Who does what](locale-v1/who-does-what.md), with the flow.
- [The card and activation](locale-v1/card.md).
- [The tag](locale-v1/tag.md): what is accepted and refused.
- [The message](locale-v1/message.md) and [the agent's duties](locale-v1/duties.md).
- [6, 7, build, conformance](locale-v1/6-the-orchestrator.md).
