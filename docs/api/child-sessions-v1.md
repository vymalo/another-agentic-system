# A2A extension: child sessions (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/child-sessions/v1`
- **Status:** ✅ built · both sides built; the agent's half ran against the orchestrator on the pinned adam in `dev/agents-e2e.sh`, by hand (no green CI run found). A person's start, steer and stop are proven on a mock only; the web's cards are unverified ([details](child-sessions-v1/verified-and-unverified-2026-11-18.md)).
- **Decided in:** [ADR 0072](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md).
- **Defined by:** this system. **Served by:** agents that run helpers as sessions. **Used by:** the orchestrator, for the person.

## Purpose

An agent starts a helper, keeps working, reads its report and sends it more messages. The helper is a **session**: a conversation of its own, held open between messages when started "keep open". Without the extension a client sees the helper only as a step of the parent's task. With it, the person follows each round, talks to the session, stops a round, closes or starts one, and opens the helper as a thread. Without the extension nothing changes.

![A session's life](child-sessions-v1/flow.svg)

## Parts

- [Words](child-sessions-v1/words.md).
- [The card](child-sessions-v1/card.md) and [its `config`](child-sessions-v1/card-config.md).
- [Amendments](child-sessions-v1/amendments.md): what changed after the first version.
- [2 to 5](child-sessions-v1/2-activation.md): activation, starting and talking to a session.
- [6 to 9](child-sessions-v1/6-closing-a-session.md): closing, refusals, security.
