# A2UI actions: input rules and delivery

4. Applies the usual input rules. The thread must be the person's own (404) and the URL's agent the thread's (409). No run may be open (409), and the thread must not be finished (409; a message is served). The `runId` must be new (422), and no message, `resume` or cancel comes with it (422). A run is open exactly while the thread is `queued` or `working`, so an action can only be sent while the thread **waits** (`blocked`).
5. Writes `ui_action` (attributed to the user; the log's time is the action's time) and one outbox row, under the idempotency key `agui:<threadId>:run:<runId>`.
6. Delivers it as a message with one data part (`application/a2ui+json`, the media type on the part and in `metadata.mimeType`) holding `[{"version": "1.0", "action": {"name", "surfaceId", "sourceComponentId", "timestamp": <RFC 3339>, "context"}}]`: **exactly the five members**. On a thread blocked by the agent it continues the **same A2A task**, as a message does. `userMessage` and `metadata` are dropped, never forwarded (ADR 0075, decision 4); `a2uiRendererDataModel` is not sent (ADR 0013).

The frame is a `vymalo.action` activity ([outbound](../outbound/frames-cards.md)).
