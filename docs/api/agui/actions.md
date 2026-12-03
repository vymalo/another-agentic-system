# AG-UI binding: Actions

This page is part of [AG-UI binding](../agui.md).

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

**A Choices answer.** The `Choices` component of the web's UI catalog ([`ui-catalog-v1.md`](../ui-catalog-v1/4-in-the-log.md#choices-answers))
asks several questions at once and sends **one** action for all of them: `name` is the component's `action.event.name` (default
`answer`), `sourceComponentId` is its id, and `context` is `{"answers": [{"id": "db", "values": ["pg"]}, {"id": "auth",
"values": [], "other": "Keycloak"}, {"id": "name", "values": [], "text": "Quokka"}], "note": "by Friday"}`, one entry per question
in question order (`other` only for a question that allows it, at most 500 characters; `text` only for a typed question, at most
500 or 2,000; `note` only when the form has a free box and it is not empty, at most 2,000; the whole stays inside the 16 KiB of
`context`, and the web does not send one that does not). The orchestrator does nothing special: it is an action like
the others, and the `vymalo.action` activity carries the same `context`. A client may show an action whose `context.answers` has
this shape as **the person's answer** and not as a step: the web draws a right-aligned "Your answers" bubble above the agent's turn,
with the question and the labels of the options chosen, the words typed and the note, resolved from the surface the action names
(the question ids and the option values themselves when that surface is not in the transcript). The five kinds of question of catalog
version 7 answer in the same shape (`{"id": "budget", "values": ["250.5"]}`: a yes or no, a decimal string, a whole number, a day
`YYYY-MM-DD`, or every option of a `rank` in the person's order); the orchestrator does not read them either, the agent that asked
checks them again ([`ui-catalog-v1.md`](../ui-catalog-v1/receiving-an-answer.md#receiving-an-answer)).

### Threat model

The surface is **untrusted input from an agent**, and the click is untrusted input from a browser.
The orchestrator's part:

| Threat | Defence |
|---|---|
| A malformed or huge payload fills the log, or crashes a viewer | Envelope check and the 64 KiB and 256-message caps before anything is stored; a replay cap per surface |
| Unvalidated agent JSON reaches a viewer | It cannot: the projection relays only what `ui_surface` holds, and an operation in the log that fails the check is skipped, not relayed |
| An agent poses as another agent, or as the system | The activity is attributed by the event's actor (`vymalo.actor`), set by the orchestrator from the configured agent, never from the payload. The `iconUrl` and `agentDisplayName` an agent may put in a `createSurface` theme are relayed as sent, like everything else in the payload (the A2UI spec makes an orchestrator responsible for them). The requirement is on the renderer: label a surface by `vymalo.actor`, never by the payload's own name or icon. A renderer that draws them would let one agent pose as another |
| A user, or a forged request, acts on a surface the thread never had | The action is accepted only for a surface the log shows the thread has (and not deleted), from the thread's owner |
| A forged action carries a huge or hostile `context` | 16 KiB and the string caps, refused before storage; the context is data for the agent, never executed here |
| The orchestrator is made to fetch a URL | It never does: URLs in a surface are the renderer's to show or refuse (http(s) only, ADR 0013). The only URLs the orchestrator reads are the configured agent cards |
| A card that stops advertising A2UI keeps receiving capabilities | Nothing is cached; the card is read for every message, and A2UI-specific parts go out only if it lists the extension |
| An agent floods the log with surfaces | Each part is at most 64 KiB and a surface is replayed at most 256 KiB of alive operations, but the log itself is as unbounded as an agent's text messages are: a per-turn budget is not built (open) |
| A surface arrives late, after the run | It opens a run of its own and closes it, like any late event (open question 17); it is never dropped silently |

What only the renderer can do (vocabulary, template expansion, depth, actions that never auto-send) is in
ADR 0013 and is the web's, built (2026-09-29: [`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#a2ui-surfaces));
nothing here relies on it for storage safety, and a viewer must not trust the log to be catalog-valid.

## `vymalo.*` schemas

Activity types, metadata keys and custom capability keys carry the `vymalo.` prefix or a URI we
own, as the spec asks of vendor keys. A client that knows none of them still sees conforming runs.

### Activity contents
