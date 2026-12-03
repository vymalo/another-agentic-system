# A2A extension: UI catalog (v1): A surface sent again

This page is part of [A2A extension: UI catalog (v1)](../ui-catalog-v1.md).

## 1. The catalog (continued)

#### A surface sent again

An agent's plan is one surface that it sends again each time the plan changes. These rules say what that is, in the order they apply.

1. **The same `surfaceId` is the same surface** (A2UI). In one run, the orchestrator sends the whole surface each time as an
   `ACTIVITY_SNAPSHOT` with `replace: true`, and the client replaces the part where it stands ([`agui.md`](../agui/a2ui-generative-ui.md#surfaces-in-the-projection)).
2. **A `createSurface` for a surface that exists starts it over**: its components and its data model are gone and the ones that follow are
   the surface (A2UI's rule; *verified 2026-11-14* in the reducer the web uses). So **everything before the last `createSurface` of a
   surface is dead**: a client reads only the operations from the last one, and the size limit of the surface counts only those (the limit is
   **64 KiB** of the operations written as JSON, 65,536 bytes of UTF-8, and **400 components** of the surface once applied: the web's `MAX_BYTES`
   and `MAX_COMPONENTS` and [ADR 0013](../../architecture/09-architecture-decisions.md) decision "Limits, as built", *verified 2026-11-14* in
   `web/src/features/chat/lib/a2ui/limits.ts` and `prepare.ts`). The orchestrator has two limits of its own and neither is this one: a payload
   of at most 64 KiB (`MAX_OPERATIONS_BYTES` in `orchestrator/crates/core/src/ui.rs`, the same figure, so that a payload the client would refuse is never stored;
   it has no bound on components) and **256 KiB** (262,144 bytes) of the **alive** operations of a surface that its projection replays (`MAX_SURFACE_BYTES`, *verified 2026-11-14* in the same file),
   which is not a limit a client applies.
   The orchestrator's projection follows the same rule per surface: a `createSurface` for a surface it holds drops that surface's earlier operations
   (they are neither replayed nor counted), so a surface sent again whole is replayed as one copy ([`agui.md`](../agui/a2ui-generative-ui.md#surfaces-in-the-projection)). The client
   skips the dead ones **only when every operation before that `createSurface` names the same surface as it does**; a payload in which any
   earlier operation names another surface is not cut at all and is refused whole by the check of its shape (rule `surfaces`). An `updateComponents` for a surface that is not there, because it was deleted by a `deleteSurface` before it or never created, is **refused as a whole** (rule `shape`); a `createSurface` after a `deleteSurface` makes the surface again. (Which layer does what: the **projection** replays what the log holds. A `deleteSurface` ends a surface and its operations are no longer held, whatever its size; a later operation for the same id, with no `createSurface`, is replayed as a surface of its own, because the projection does not judge a surface. The **client's validator** is what refuses it, as the sentence above says (rule `shape`). The projector does not drop such an update: that would change the frames of the live stream for a case the client already refuses.) An `updateComponents` alone does not start anything over: it adds
   to the components and replaces those that have the same `id`.
3. **A copy of a surface that is not a plan.** Each run that sends the surface holds a copy of it in the conversation. The newest copy is
   the live one; an older copy draws one line, "This interface was updated further down.", and nothing when the newest copy deletes the
   surface. **"Answered" belongs to the copy** ([Answered forms](1-the-catalog-continued.md#answered-forms)): a copy of a form is answered when the person has acted
   after the message that holds *that copy*, so a later copy of an answered form is open (an agent that asks again uses a new `surfaceId`).
4. **A [plan](the-plan.md#the-plan) is matched by its `surfaceId`, and it never rewrites what the person saw.** The copies of a plan are matched by
   `surfaceId` within the thread, whatever their activity key or their run: a run that starts again gives a copy a new key and it is the same
   plan, and a `deleteSurface` followed by a `createSurface` under the same id is the same plan sent again. The thread is cut into
   **stretches** by the messages of a person (a message whose author is a person; a steer is one; the action that answers a form is not).
   Copies of one plan with no message of a person between them are **one drawing**: it stands where the first of them stands and shows the
   newest of them. A copy that arrives after a message of a person starts a **new drawing** where it arrives. An earlier drawing **stays as
   it was when the person wrote** (the newest copy of its stretch), read-only like every plan, under the line "This plan was updated further
   down." (plain text, not a link). Only the thread's newest drawing is live: it is what the Plan tab pins and what the announcer speaks of.
   So the page holds at most one drawing of a plan per stretch, never one per copy, and a person is never shown approving words they did
   not see. Every copy stays in the log and in the export: all of this is presentation.
5. **A form and a plan never meet.** A surface that holds a `Choices` is not a plan (it is refused if its id says it is, rule `action`),
   so rule 4 never touches a form. A form sent again under its id follows rule 3. **A re-ask is a new surface with a new `surfaceId`**, as
   [version 7](receiving-an-answer.md#receiving-an-answer) says; an agent never relies on rules 3 and 5 to ask again.

Vectors for rule 2 (`restarts`: the operations of one activity and the index of the first operation that is alive; the block holds
**6 cases**):

```json restarts
[
  {"because": "one create and one update: all alive", "operations": [{"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "A"}]}}], "from": 0},
  {"because": "the surface sent again whole: only the last copy is alive", "operations": [{"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "A"}]}}, {"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "B"}]}}], "from": 2},
  {"because": "three copies", "operations": [{"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "A"}]}}, {"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "B"}]}}, {"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "C"}]}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "D"}]}}], "from": 4},
  {"because": "an update alone does not start over", "operations": [{"version": "v0.9.1", "createSurface": {"surfaceId": "plan-1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "A"}]}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-1", "components": [{"id": "root", "component": "Text", "text": "B"}]}}], "from": 0},
  {"because": "a create for another surface is not a restart of this one, and the payload is left whole for the shape check", "operations": [{"version": "v0.9.1", "createSurface": {"surfaceId": "s1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "updateComponents": {"surfaceId": "s1", "components": [{"id": "root", "component": "Text", "text": "A"}]}}, {"version": "v0.9.1", "createSurface": {"surfaceId": "s2", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}], "from": 0},
  {"because": "an earlier operation names another surface than the last createSurface: nothing is cut, the payload is left whole for the shape check", "operations": [{"version": "v0.9.1", "createSurface": {"surfaceId": "s1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "createSurface": {"surfaceId": "s2", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}, {"version": "v0.9.1", "createSurface": {"surfaceId": "s1", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}}], "from": 0}
]
```

Vectors for rules 3 and 4 (`copies`: the copies of surfaces in the order the transcript holds them, each in a message of its own, and, where an
item is `{"person": true}`, a message of a person; `key` is the activity key of a copy, `marker` which operations it holds, `deleted` that its
operations delete the surface; `result` has one entry per copy (not per person): `draws:<marker>` the content of that copy, `older` the line of
rule 3, `older-plan:<marker>` an earlier drawing of a plan, showing that copy, under its line, `nothing` a later copy of a drawing, `gone`
that the drawing is of a deleted surface and draws nothing; and `pinned`, the marker of the plan that is pinned, `null` with none. The first
eight cases are those of before the stretches and are unchanged, for none has a person between its copies; the others are new; the block holds **17 cases**):

```json copies
[
  {"because": "a plan in three runs is drawn once, where it first stood, from the newest copy", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "B"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "C"}], "result": ["draws:C", "nothing", "nothing"], "pinned": "C"},
  {"because": "a plan with one copy is drawn where it is, and pinned", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}], "result": ["draws:A"], "pinned": "A"},
  {"because": "a surface that is not a plan: the older copy says it was updated further down", "copies": [{"key": "a2ui-3", "surfaceId": "s1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "s1", "marker": "B"}], "result": ["older", "draws:B"], "pinned": null},
  {"because": "a form sent again under its id is a surface that is not a plan: the newest copy is live", "copies": [{"key": "a2ui-4", "surfaceId": "ask", "marker": "A"}, {"key": "a2ui-4", "surfaceId": "ask", "marker": "B"}, {"key": "a2ui-4", "surfaceId": "ask", "marker": "C"}], "result": ["older", "older", "draws:C"], "pinned": null},
  {"because": "two plans: each is drawn once; the pinned one is the plan sent last", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-8", "surfaceId": "plan-2", "marker": "B"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "C"}], "result": ["draws:C", "draws:B", "nothing"], "pinned": "C"},
  {"because": "two plans, the second sent last", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "B"}, {"key": "a2ui-8", "surfaceId": "plan-2", "marker": "C"}], "result": ["draws:B", "nothing", "draws:C"], "pinned": "C"},
  {"because": "a plan beside a form: the form keeps the rule of its own", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-5", "surfaceId": "ask", "marker": "B"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "C"}, {"key": "a2ui-5", "surfaceId": "ask", "marker": "D"}], "result": ["draws:C", "older", "nothing", "draws:D"], "pinned": "C"},
  {"because": "no plan", "copies": [{"key": "a2ui-5", "surfaceId": "ask", "marker": "A"}], "result": ["draws:A"], "pinned": null},
  {"because": "copy, a message of the person, copy: two drawings; the first is what the person saw, the second is live", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"person": true}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "B"}], "result": ["older-plan:A", "draws:B"], "pinned": "B"},
  {"because": "copies with different keys and one surfaceId, no person between: one drawing, from the newest", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-9", "surfaceId": "plan-1", "marker": "B"}, {"key": "a2ui-12", "surfaceId": "plan-1", "marker": "C"}], "result": ["draws:C", "nothing", "nothing"], "pinned": "C"},
  {"because": "the plan sent again in a new job, after the person wrote: a new key, a new drawing, the first kept as it was", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"person": true}, {"key": "a2ui-9", "surfaceId": "plan-1", "marker": "B"}], "result": ["older-plan:A", "draws:B"], "pinned": "B"},
  {"because": "two copies, the person, two copies: the first drawing shows the newest of its stretch", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "B"}, {"person": true}, {"key": "a2ui-9", "surfaceId": "plan-1", "marker": "C"}, {"key": "a2ui-9", "surfaceId": "plan-1", "marker": "D"}], "result": ["older-plan:B", "nothing", "draws:D", "nothing"], "pinned": "D"},
  {"because": "a delete and a create under the same id in one stretch are one plan sent again", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "B", "deleted": true}, {"key": "a2ui-9", "surfaceId": "plan-1", "marker": "C"}], "result": ["draws:C", "nothing", "nothing"], "pinned": "C"},
  {"because": "a plan whose newest copy deletes it draws nothing and is not pinned", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "plan-1", "marker": "B", "deleted": true}], "result": ["gone", "nothing"], "pinned": null},
  {"because": "the plan sent last was deleted: the plan before it is pinned", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-8", "surfaceId": "plan-2", "marker": "B"}, {"key": "a2ui-8", "surfaceId": "plan-2", "marker": "C", "deleted": true}], "result": ["draws:A", "gone", "nothing"], "pinned": "A"},
  {"because": "two plans interleaved across stretches: each has a drawing per stretch; the pinned one is the plan sent last", "copies": [{"key": "a2ui-3", "surfaceId": "plan-1", "marker": "A"}, {"key": "a2ui-8", "surfaceId": "plan-2", "marker": "B"}, {"person": true}, {"key": "a2ui-12", "surfaceId": "plan-1", "marker": "C"}, {"key": "a2ui-13", "surfaceId": "plan-2", "marker": "D"}], "result": ["older-plan:A", "older-plan:B", "draws:C", "draws:D"], "pinned": "D"},
  {"because": "a surface that is not a plan whose newest copy deletes it: the older copy draws nothing, and the newest draws nothing", "copies": [{"key": "a2ui-3", "surfaceId": "s1", "marker": "A"}, {"key": "a2ui-3", "surfaceId": "s1", "marker": "B", "deleted": true}], "result": ["gone", "gone"], "pinned": null}
]
```

Vectors for rule 3 on a form (`answered`: the copies of one form and the messages of the person, in the order the transcript holds them, each copy in a message of its own; `result`: whether each copy is `answered` or `open`; the block holds
**4 cases**):

```json answered
[
  {"because": "a form and the person's message after it: answered", "items": ["A", "person"], "result": ["answered"]},
  {"because": "a copy of an answered form that came after the person's message is open: it belongs to the copy", "items": ["A", "person", "B"], "result": ["answered", "open"]},
  {"because": "two copies and then the person: both are answered", "items": ["A", "B", "person"], "result": ["answered", "answered"]},
  {"because": "a form with nobody after it: open", "items": ["A"], "result": ["open"]}
]
```
