# AG-UI binding: Actions (2 of 7)

[All parts](../actions.md)

4. applies the usual rules of an input: not someone else's thread (404), the URL's agent is the
   thread's (409), no run is open (409), the thread is not finished (409; a message is served, see above), the `runId` is new (422),
   and no message, `resume` or cancel comes with it (422). Since a run is open exactly while the thread
   is `queued` or `working`, an action can only be sent while the thread **waits** (`blocked`);

5. writes `ui_action` (attributed to the user; the log's own time is the action's time) and one outbox
   row, under the idempotency key `agui:<threadId>:run:<runId>`;

6. delivers it as a message with one data part (`application/a2ui+json`, the media type on the part and
   in `metadata.mimeType`) holding `[{"version": "1.0", "action": {"name", "surfaceId",
   "sourceComponentId", "timestamp": <RFC 3339>, "context"}}]` — **exactly the five members**. On a thread
   blocked by the agent it continues the **same A2A task**, as a message does. `userMessage` (text the agent
   wrote for the click) and `metadata` are dropped: neither is ever forwarded (ADR 0075, decision 4);
   `a2uiRendererDataModel` is not sent (ADR 0013).
