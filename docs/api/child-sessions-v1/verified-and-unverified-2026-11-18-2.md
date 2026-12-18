# A2A extension: child sessions (v1): Verified and unverified (2026-11-18), part 2

Part 2 of [A2A extension: child sessions (v1): Verified and unverified (2026-11-18)](verified-and-unverified-2026-11-18.md).

- *Verified 2026-11-27 (S5):* an agent's half under this page against the real agent, in `dev/agents-e2e.sh` on the pinned adam (`sha-9f90f1e`) against the orchestrator. The chat's model starts its `planner` as a kept-open session (`subagent_start`, `keep_open: true`), the round's report comes back into the chat's own turn. The session is one child thread of the parent (not one per round), the person sends that thread a second round and closes it. The parent's log holds `child_session_opened`, both reports and `child_session_closed` once, and the AG-UI stream has the parent's `vymalo.session` card and the child's `session-self` card closed. Of the person's half, send and close ran there; start, steer and stop are proven only on the WireMock agent (`dev/child-sessions-e2e.sh`). The web's cards remain unverified.

Next: [part 3](verified-and-unverified-2026-11-18-3.md).
