# AG-UI binding: Actions (1 of 7)

[All parts](../actions.md)

## A2UI (generative UI) (continued)

### Actions

A click on an A2UI `Button` with an `event` action reaches `POST /agui/agents/{agentId}` as a run whose
`forwardedProps.a2uiAction.userAction` holds the action and whose `messages` hold nothing new. The
orchestrator:

1. reads the action (`name`, `surfaceId`, `sourceComponentId` strings, `context` an object): otherwise
   **422**;

2. checks the sizes (256 bytes for the three strings, 16 KiB for `context`): otherwise **413**;

3. checks that the thread **has the surface now** and that its operations are A2UI `"1.0"`: otherwise
   **422**. An action for a surface that was never sent, that was deleted, on a thread that does not exist
   yet, or on a surface from before the cutover (`the surface "s1" was made by an earlier version of A2UI and
   cannot be acted on`) reaches nothing. A **trusted card**'s id (`trusted-<seq>`, ADR 0083) is the one
   other id an action may name: a card is not a surface, so it is accepted with no surface check and no
   dialect check, and an id that is neither a surface nor a card of the thread is still the 422 above;
