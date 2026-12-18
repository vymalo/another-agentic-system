# A2A extension: child sessions (v1): 6. Closing a session, part 11

Part 11 of [A2A extension: child sessions (v1): 6. Closing a session](6-closing-a-session.md).

`CancelTask` of a round makes a kept-open session idle; a close closes it and a later message is refused. Without activation a child context is `InvalidParams` and the parent's task carries nothing of this page. The orchestrator's side is tested on the fake agent's word `child-sessions` and, since S2f, on a WireMock agent (`dev/wiremock/sessions`, `dev/child-sessions-e2e.sh`).
