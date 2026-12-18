# Trusted components: what is recorded

## The record

A request is one event, `trusted_request`, `{component, hints}`, the agent as actor. It moves no state and opens no run of its own while the thread's run is open. It is projected as one `ACTIVITY_SNAPSHOT`:

```
ACTIVITY_SNAPSHOT {
  messageId: "trusted-<seq>", activityType: "vymalo.trustedRequest", replace: false,
  content: {component, hints, at},
  metadata: {"vymalo.actor": {"type": "agent", "name": "coder"}}
}
```

Two requests are two cards. The client draws the interface, the mark and "the agent can't see this": an agent-drawn surface can never produce that frame. A reader of a shared thread does not see the card.

## A client without the extension

It ignores the request ([ADR 0008](../../architecture/09-architecture-decisions.md)). The agent says what to do, and the client offers the link to the screen that does it: words and a link, never a plain form.
