# A2UI actions

A click on an A2UI `Button` with an `event` action reaches `POST /agui/agents/{agentId}` as a run whose `forwardedProps.a2uiAction.userAction` holds the action and whose `messages` hold nothing new. The orchestrator:

1. Reads the action (`name`, `surfaceId`, `sourceComponentId` strings, `context` an object); otherwise **422**.
2. Checks the sizes (256 bytes for the three strings, 16 KiB for `context`); otherwise **413**.
3. Checks the thread **has the surface now** and its operations are A2UI `"1.0"`; otherwise **422**. An action for a surface never sent, deleted, on a thread that does not exist yet, or from before the cutover (`the surface "s1" was made by an earlier version of A2UI and cannot be acted on`) reaches nothing. A **trusted card**'s id (`trusted-<seq>`, ADR 0083) is the one other id an action may name: a card is not a surface, so it needs no surface or dialect check. An id that is neither is the 422.
