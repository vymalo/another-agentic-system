# A2A extension: UI catalog (v1): The plan

This page is part of [A2A extension: UI catalog (v1)](../ui-catalog-v1.md).

## 1. The catalog (continued)

#### The plan

A **plan** is a surface whose `surfaceId` **starts with `plan-` and has at least one more character** (case counts: `Plan-1` and `plan1`
are not plans, and neither is `plan-`). That is the whole hook, and it is the id and not a member of `createSurface` because the id is
the one thing every layer between the agent and the screen already carries and keys on (the A2A part, the envelope check of the
orchestrator, the log, the snapshot, the client); no layer has to learn a new member, and an agent that speaks only the A2UI of this
page can write it. A client **never** guesses a plan from the type of a component: a `Checklist` is a plan only inside a surface with such
an id.

A plan is **read, never answered**: nothing in it sends or asks anything. A surface with such an id that holds something the person can answer is refused (**rule `action`**, "is a plan, which holds nothing the person can
answer or send"). In this catalog that is: a `Choices`; a `TextField` or a `CheckBox` of the basic catalog, an input, **with or without an action**;
and a basic `Button` whose action is an `event` the agent would receive. A `Button` that only opens a link (`functionCall` `openUrl`) or only puts a
message in the box (`userMessage`) sends nothing to the agent and is allowed. What else it holds is up to the
agent; the usual plan is a `Column` of a `Text` and a `Checklist`. The agent sends it **whole** each time it changes, with the same id:

```json
[
  {"version": "v0.9.1", "createSurface": {"surfaceId": "plan-run-7", "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat"}},
  {"version": "v0.9.1", "updateComponents": {"surfaceId": "plan-run-7", "components": [
    {"id": "root", "component": "Column", "children": ["steps"]},
    {"id": "steps", "component": "Checklist", "title": "Plan", "items": [
      {"label": "Read the failing test", "state": "done"},
      {"label": "Fix the parser", "state": "doing", "note": "The second branch of `parse_group`"},
      {"label": "Port it to the CLI", "state": "dropped", "note": "Out of scope: the CLI does not parse"},
      {"label": "Open the pull request", "state": "todo"}
    ]}
  ]}}
]
```

**Where the person finds it.**

- **In the conversation**, one drawing per stretch of the thread ([rule 4](a-surface-sent-again.md#a-surface-sent-again)): a section named "Plan from <the agent>". The
  newest drawing changes in place as copies arrive; an earlier one stays as it was, under "This plan was updated further down.".
- **Pinned in the thread's panel**: the **latest plan of the thread** (the plan surface sent last) is the **Plan** tab of the panel
  ([`web/DESIGN.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/DESIGN.md#panel)), a third tab beside Activity and Sources that exists only while the thread has a plan, with
  its progress (`2/5`) after its name. It shows the newest copy, the same one the newest drawing does. A thread may hold several plans
  (`plan-a`, then `plan-b`), each with its drawings; **the pinned one is the newest plan that still exists**: when the plan sent last was
  deleted (`deleteSurface`) the one before it is pinned, and with none there is no tab. A plan the agent deleted draws nothing. The tab says
  its progress after its name only when there is something to count (a total of 0, say every item dropped, says nothing).
- **Announced, politely.** The plan in the conversation holds a status region (`role="status"`, polite) that says **"Plan updated: 2 of 5
  done"** ("N of M" is the **sum** over every `Checklist` of the surface: the items done, and the items that are not dropped; "Plan updated" when it has
  none) after the plan has changed and has been **quiet for
  0.8 s** and at the latest **5 s** after the burst began, so a burst of updates is one announcement and the last state is the one said, and a
  plan that is updated more often than every 0.8 s is still announced. Only the newest drawing is announced. A plan that changes within **1 s** of the client first drawing it is still arriving (a replay, or a transcript that has not yet switched to the thread), and nothing is said. What the client remembers to
  tell that the plan changed is keyed by the thread and the plan's `surfaceId`. It says nothing for the first copy the client draws
  (the person reads it where it stands: a thread opened later draws the plan as it is, and so does a client that was not showing the plan
  when the agent sent its first copies), nothing for the words the agent streams (the region reads the plan only), and nothing when a copy
  changes nothing. What the client remembers of a plan, to know that it changed, is the page's and not the component's: the message that
  draws a plan may be drawn again (when its run ends, say) and the announcement waiting for its quiet must survive it.

```mermaid
sequenceDiagram
  accTitle: Interaction: the plan
  accDescr: A sequence diagram, between Agent, Orchestrator, Web (conversation), Web (Plan tab).
  autonumber
  participant A as Agent
  participant O as Orchestrator
  participant W as Web (conversation)
  participant P as Web (Plan tab)

  A->>O: run 1: createSurface plan-7 + updateComponents (2 of 5 done)
  O-->>W: ACTIVITY_SNAPSHOT a2ui-3, the whole surface
  W->>W: draws the plan where it stands, says nothing
  A->>O: run 1: createSurface plan-7 + updateComponents (3 of 5 done)
  O-->>W: ACTIVITY_SNAPSHOT a2ui-3 (replace): the part is replaced in place
  W->>W: quiet for 0.8 s, then says "Plan updated: 3 of 5 done"
  Note over A,W: the person writes a message
  A->>O: run 2: createSurface plan-7 + updateComponents (4 of 6 done, one dropped)
  O-->>W: ACTIVITY_SNAPSHOT a2ui-9 in run 2's message
  W->>W: a new drawing where it arrives, the first stays as the person saw it (updated further down)
  W->>P: the newest drawing's plan: the Plan tab shows the same copy, "4/5"
```

Vectors for the plan's progress (`plan-progress`: the `items` of each `Checklist` of a plan, one list per checklist, and the progress as `[done, total]`, `null` when the plan has no checklist; the block holds
**4 cases**):

```json plan-progress
[
  {"because": "two checklists in one plan: the numbers are the sums, a dropped item in neither", "checklists": [[{"label": "x", "state": "done"}, {"label": "x", "state": "todo"}], [{"label": "x", "state": "done"}, {"label": "x", "state": "dropped"}]], "progress": [2, 3]},
  {"because": "every item of the only checklist dropped: nothing to count", "checklists": [[{"label": "x", "state": "dropped"}, {"label": "x", "state": "dropped"}]], "progress": [0, 0]},
  {"because": "one checklist of dropped items beside one of work to do", "checklists": [[{"label": "x", "state": "dropped"}], [{"label": "x", "state": "done"}, {"label": "x", "state": "todo"}]], "progress": [1, 2]},
  {"because": "a plan with no checklist has no progress", "checklists": [], "progress": null}
]
```

**What an agent sends.** The whole surface each time: a `createSurface` and an `updateComponents` with the changed components (or all of
them), under one id. The size of what the client reads is that of the last copy ([rule 2](a-surface-sent-again.md#a-surface-sent-again)). The orchestrator's
replay of a surface is capped at 256 KiB of the operations that are **alive** ([`agui.md`](../agui/a2ui-generative-ui.md#surfaces-in-the-projection)): the copies a
later `createSurface` made dead are dropped, so a plan that is sent very many times is still replayed as its newest copy. Only one copy that
itself is over 256 KiB stops, which a payload of at most 64 KiB makes hard to reach without many `updateDataModel` or `updateComponents`
since the last `createSurface`. A surface that stopped is shown again by the next `createSurface` whose copy fits.

Vectors for what a surface may be and hold (`v8-surfaces`: `files`, the files the thread holds, each with its `sha256` and whether its
`kind` is an `image`; and `cases`, each a surface with its `components` (the operations are one `createSurface` for the `surfaceId`, `s1`
unless the case says, and one `updateComponents` with these; the case's `catalog` is this catalog when absent and `basic` for the A2UI basic catalog
`https://a2ui.org/specification/v0_9_1/catalogs/basic/catalog.json`; its `operationsAfter` are operations that follow) and its `result`: `drawn`,
`pending`, `deleted` or `refused:<rule>`; `noCreate` says that the operations are `operationsAfter` alone; the block holds **46 cases**). The catalog is version 8's and the thread's version is 8:

The block `v8-surfaces` is a file of its own, because it is too long for a page: [`examples/ui-catalog/v8-surfaces.json`](../examples/ui-catalog/v8-surfaces.json).

##### Tests of the page

The numbers this page states about version 8 are tied to the code by a test that reads the page: 4 ids to a question, 8 to a form, 200 characters
of a note, the seven components, the 0.8 s and 5 s of the announcer, and which components write `weight`.

The web's tests read this page: its vectors run through the validator of the web (`prepareSurface`) and its own reading of a
checklist, the transcript model of the `copies` through the functions that place and pin a plan, the page's schemas are compared
with `catalog.json`, and **a test takes the additions of version 8 away from the catalog and recomputes the digest of version 7**
(`sha256:6df9a37d0ae6fa53b8d22145dc1b5674b6d3f228d1c1b83b2ec640d7b3093d49`), so that the page cannot say what the code does not, nor
the code add what the page does not say.

## 2. Digest, version and the lock

- `digest = "sha256:" + lowercase hex(SHA-256(UTF-8(canonical(catalog))))`. The canonical form is JSON with object
  keys sorted, no whitespace, strings escaped as `JSON.stringify` and `serde_json` do, and integers in decimal: RFC
  8785 restricted to our inputs. A catalog with a non-ASCII key or a fractional number is refused rather than
  canonicalised, so that the sort order of code points and of UTF-16 units agree. Implementations sort explicitly
  (they do not rely on the order of a map type).
- **Known-answer vector** (computed 2026-10-01 with Python `json.dumps(sort_keys=True, separators=(',', ':'),
  ensure_ascii=False)` and SHA-256):
  input
  `{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}`,
  canonical form
  `{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"properties":{"component":{"const":"Note"},"text":{"maxLength":10,"type":"string"}},"required":["component","text"],"type":"object"}}}`,
  digest `sha256:a237e931c3a02fc72b214561e3a52d33eaf0e29c9306bbe0ef7b3da238507293`. Every implementation (the
  orchestrator's core, the web, adam-rs) pins it in a test.
- `version` is an integer from 1, **bumped by hand on every change** of the catalog. It orders catalogs: the newest is
  the one with the highest `version`.
- The web keeps `catalog.lock.json`, `{"version": n, "digest": "sha256:…"}`, beside `catalog.json`. A test recomputes
  the digest and fails when the catalog changed without a new lock, and when a lock has a new digest under the same
  version, so a version never names two catalogs.

## 3. From the web to the orchestrator

A run (`POST /agui/agents/{agentId}`, see [`agui.md`](../agui/run-binding.md#run-binding)) may carry the catalog in
`forwardedProps["vymalo.uiCatalog"]`:

```json
{"vymalo.uiCatalog": {
  "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat",
  "version": 1,
  "digest": "sha256:<64 hex>",
  "catalog": {"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "components": {"Text": {}, "Column": {}}}
}}
```

(`components` is shortened here; it holds the schemas of section 1.)

**When the web sends it.** On a run that creates a thread; and on any later run when the thread's
`STATE_SNAPSHOT` has no `uiCatalog`, or the web's own `version` is higher than the thread's, or the versions are equal
and the digests differ. An older UI sends nothing. The member is merged with whatever else the run carries (an
`a2uiAction`, a release, a gate).

**What the orchestrator checks, before anything is written:**

| Rule | Refusal |
|---|---|
| The member is an object of the shape above; `catalog.catalogId` equals `catalogId`; `catalogId` is an absolute https URL of at most 256 bytes; `version` is 1 to 1,000,000; `digest` matches `^sha256:[0-9a-f]{64}$` **and** equals the recomputed digest | 400, naming the rule |
| The serialised `catalog` is at most 64 KiB | 413 |
| At most 64 components; keys match `^[A-Z][A-Za-z0-9]{0,63}$`; nesting at most 32 deep; section 1's rules hold (no `$ref`, ASCII keys, integers only, no `functions` or `theme`) | 400, naming the rule |
| Each component schema compiles as JSON Schema 2020-12 (no remote resolution) and has `properties.component.const` equal to its key | 400, naming the component |

The member is read on every run, like `vymalo.gate`, and applies only when the run applies an input: a run that only
attaches to a thread ignores it.
