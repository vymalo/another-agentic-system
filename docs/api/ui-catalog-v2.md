# A2A extension: UI catalog (v2)

- **URI:** `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2`
- **Status:** ✅ built · **built 2026-11-20** (the A2UI v1.0 cutover, [epic #380](https://github.com/vymalo/another-agentic-system/issues/380),
  [ADR 0075](../architecture/09-architecture-decisions.md), decision 9). The contract was written 2026-11-19 (slice C0); the
  orchestrator's side (S1), the web's (S2), the dev stack's (S3) and adam-rs's (A1 and A2) are the cutover's sides, built
  as [`extensions.md`](extensions.md) says. [`ui-catalog-v1.md`](ui-catalog-v1.md) is retired and no longer detected.
- **Replaces:** [`ui-catalog/v1`](ui-catalog-v1.md), **retired at the cutover**. That page stays as the record of v1. A
  reader of v1 cannot read this page's document, so this is a new URI and not an edit ([`extensions.md`](extensions.md)).
- **Decided in:** [ADR 0075](../architecture/09-architecture-decisions.md) (decision 5, and the owner's answers of
  2026-11-19), which amends [ADR 0023](../architecture/09-architecture-decisions.md) and
  [ADR 0013](../architecture/09-architecture-decisions.md). The agent side is adam-rs
  [ADR 0056](https://github.com/vymalo/another-adam-rs/blob/1b32453f42d2c7533e081e600c58c1461055b2d3/docs/decisions/0056-a2ui-v1-0-only-a-hard-cutover.md).
- **Defined by:** the web (the catalog). **Carried by:** the orchestrator. **Used by:** agents that speak A2UI v1.0.

## Purpose

The same as v1: an agent learns which components the person's screen can draw, answers and asks through them, and keeps
working when the chat is opened from a newer or an older version of the UI. It uses only the A2A card, A2A message
metadata, A2UI's own capabilities and one MCP tool. What changes is the A2UI version under it: **A2UI v1.0 only**, with
no second dialect. This page is written so that a second client (a Flutter app, say) can implement it.

Facts about A2UI are marked *verified* (with a date and a source) or *unverified*; see
[Verified and unverified](ui-catalog-v2/8-what-the-web-does-with-a-surface/verified-and-unverified-2026-11-19.md#verified-and-unverified-2026-11-19).

## What changed from v1

Everything else is v1's, unchanged in meaning: the components, the forms and their answers, the ledger, the refetch, the
forms catalog of an ask, and the web's rules on a surface.

| What | v1 | v2 |
|---|---|---|
| This extension's URI | `…/ui-catalog/v1` | `https://agents.vymalo.com/a2a/extensions/ui-catalog/v2` |
| The document | `{catalogId, components}` | `{catalogId, protocolVersion, components}`, `protocolVersion` exactly `"1.0"` |
| `catalogId` | `https://agents.vymalo.com/a2ui/catalogs/chat` | the same (owner, 2026-11-19) |
| Catalog `version` | 1 to 8 | **9** onwards (owner, 2026-11-19) |
| Digest | over the v1 document | over the v2 document, so every digest changes; [a new vector](ui-catalog-v2/2-digest-version-and-the-lock/2-digest-version-and-the-lock.md#2-digest-version-and-the-lock) |
| The A2UI entry of the card | `https://a2ui.org/a2a-extension/a2ui/v0.9.1` | `https://a2ui.org/a2a-extension/a2ui/v1.0` |
| A2UI capabilities on a message | `a2uiClientCapabilities` keyed `"v0.9.1"` | `a2uiRendererCapabilities` keyed `"1.0"` |
| `version` of every A2UI message | `"v0.9.1"` | `"1.0"` |
| The basic catalog id | `…/v0_9_1/catalogs/basic/catalog.json` | `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json` |
| A turn without capabilities | (no rule) | the agent draws nothing ([No capabilities, no surface](ui-catalog-v2/2-digest-version-and-the-lock/5-to-the-agent-the-extension-4.md#no-capabilities-no-surface)) |
| An action | `{version, action: {five members}}` | the same five members, `"version": "1.0"`, and nothing else ([Actions](ui-catalog-v2/2-digest-version-and-the-lock/no-capabilities-no-surface-2.md#actions)) |
| A surface of an earlier version | (none) | shown as made by an earlier version, its actions refused ([section 9](ui-catalog-v2/8-what-the-web-does-with-a-surface/9-surfaces-from-before-the-cutover.md#9-surfaces-from-before-the-cutover)) |

## Who does what

| Part | Does |
|---|---|
| **Web** | Owns the catalog (`catalog.json`, its `version` and digest), sends it to the orchestrator at conversation start and when a newer one exists, validates every surface against it and refuses visibly what it cannot draw ([section 8](ui-catalog-v2/8-what-the-web-does-with-a-surface/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface)). |
| **Orchestrator** | Checks the catalog as a document (it does not interpret it), records it once per digest as a `ui_catalog` event, tells the agent about the thread's current catalog on each message, and serves the refetch (`get_ui_catalog` on [the thread tools](thread-tools-v1.md)). |
| **Agent** | Lists this extension and A2UI v1.0 in its card, reads the catalog, turns it into something its model can call, emits A2UI v1.0 surfaces that name our `catalogId` only in a turn that offers them, and refetches when its copy may be stale. |

## The handshake

```mermaid
sequenceDiagram
  accTitle: Interaction: the handshake
  accDescr: A sequence diagram, between Web (catalog 9), Orchestrator, Event log, Agent (card lists ui-catalog/v2 and a2ui/v1.0).
  autonumber
  participant W as Web (catalog 9)
  participant O as Orchestrator
  participant L as Event log
  participant A as Agent (card lists ui-catalog/v2 and a2ui/v1.0)

  W->>O: run: message + forwardedProps["vymalo.uiCatalog"] (version 9, digest, catalog with protocolVersion "1.0")
  O->>O: check the document, protocolVersion, the digest, each component schema
  O->>L: ui_catalog (version 9), then user_message
  O->>A: message: metadata ui-catalog/v2 {version 9, digest, inline true}, a2uiRendererCapabilities "1.0" with inlineCatalogs [catalog]
  A-->>O: A2UI v1.0 data part: createSurface (our catalogId), updateComponents with a Choices
  O->>L: ui_surface
  O-->>W: AG-UI activity: the surface (Choices is drawn)
  W->>O: run: forwardedProps.a2uiAction (the five members)
  O->>L: ui_action
  O->>A: data part [{"version": "1.0", "action": {...}}], the same task

  Note over A,O: an agent that restarted and lost its copy
  A->>O: thread tools: get_ui_catalog {knownDigest?}
  O-->>A: {catalogId, version 9, digest, unchanged, catalog}
```

A thread's catalog moves only forward, as in v1. A thread whose current catalog is a v1 document (version 8 or lower)
moves to 9 on its next run with no migration, and its v1 catalogs stay in the log:

```mermaid
stateDiagram-v2
  accTitle: Lifecycle: the handshake
  [*] --> NoCatalog: thread created
  NoCatalog --> CurrentV9: ui_catalog version 9 recorded
  [*] --> CurrentV8: a thread from before the cutover
  CurrentV8 --> CurrentV9: the next run records version 9 (higher version)
  CurrentV9 --> CurrentV9: the same digest again (nothing recorded)
  CurrentV9 --> CurrentV10: a later v2 catalog recorded (higher version)
  CurrentV10 --> CurrentV10: an older version recorded (kept in the log, never current)
  CurrentV9 --> [*]: thread deleted (its catalogs go with its log)
  CurrentV10 --> [*]: thread deleted
```

## 1. The document

`catalogId` is `https://agents.vymalo.com/a2ui/catalogs/chat`, the same as v1. It is stable: versions are told apart by
`version` and `digest`. The document is exactly an A2UI v1.0 inline catalog with three members and nothing else:

```json
{"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0", "components": {"Text": {}, "Column": {}}}
```

(`components` is shortened here; catalog 9 below holds them all.)

The rules of the document. The first three are new in v2; the rest are v1's.

- **`protocolVersion` is required and is exactly `"1.0"`.** A2UI v1.0 reads a catalog without it as a v0.9 catalog,
  which a v1.0 runtime cannot use.
- **No other member at the root:** no `functions`, `theme`, `instructions`, `metadata`, `$defs`, `$schema`, `$id`, `title`
  or `description`. A later version of this page may add some of them; until then a document that has one is refused.
- **A component schema has no key whose name starts with `@`, no top-level `anyOf` or `oneOf`, and no
  `allowedParents` or `allowedChildren`.** A2UI v1.0 reserves the `@` prefix for its own keys and forbids a top-level
  `anyOf` or `oneOf` in a component's schema. A component's name is not `Surface`, which A2UI v1.0 reserves.
- Every component schema is self-contained JSON Schema 2020-12: no `$ref`, `$dynamicRef`, `$id` or `$anchor`, and no
  `$schema`. Keys are ASCII. Numbers in the document are integers (`maxLength: 120`, never `1.5`).
- Each schema validates the whole instance `{id, component, …}`: `properties.component.const` equals the component's
  key, and `additionalProperties` is `false`.
- Values are **literals**. Our components have no data bindings and no function calls, so an instance carries no
  `@path` and no `@call`. Since the schemas list no `@` member, an instance carries no `@catalogId`, `@accessibility` or
  `@metadata` either: its schema refuses what it does not list.
- Every schema writes out `id` (a string of 1 to 256 characters) and `component` (the constant), and, **only in the schemas that list it**,
  `weight` (a number, A2UI's layout hint): it is in `Text`, `Column`, `Choices`, `Cards`, `Mermaid`, `Image` and `Stack` and in no other component,
  so a `Checklist`, a `Timeline`, a `Table`... refuse it as they refuse any member nobody has.
- A length is counted in **Unicode code points**, not in UTF-16 units or bytes. The sizes of a surface are those of
  [section 8](ui-catalog-v2/8-what-the-web-does-with-a-surface/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface).

### What each component means

Catalog 9 has the 25 components of version 8, **each schema byte for byte the same**. So what each component draws,
the rules JSON Schema cannot say, the answers of a form, the plan and the checklist are v1's, read on these pages of
[`ui-catalog-v1.md`](ui-catalog-v1.md):

| Components | Their meaning |
|---|---|
| `Text`, `Column` | [Version 1](ui-catalog-v1/1-the-catalog/version-1-text-and-column.md#version-1-text-and-column) |
| `Choices` (a form) | [Version 2](ui-catalog-v1/1-the-catalog/version-2-slice-3-version-1-plus-choices.md#version-2-slice-3-version-1-plus-choices), [version 5](ui-catalog-v1/1-the-catalog/version-5-questions-with-a-title-a-descripti.md#version-5-questions-with-a-title-a-description-and-typed-options), [version 7](ui-catalog-v1/version-7-more-kinds-of-question/1-the-catalog-continued.md#version-7-more-kinds-of-question) (with [receiving an answer](ui-catalog-v1/receiving-an-answer/1-the-catalog-continued.md#receiving-an-answer)) and [what a question shows](ui-catalog-v1/version-8-a-question-that-shows-what-it-asks/version-8-a-question-that-shows-what-it-asks.md#a-question-shows) |
| `Cards`, `Mermaid` | [Version 3](ui-catalog-v1/1-the-catalog/version-3-slice-4-version-2-plus-cards-and-m.md#version-3-slice-4-version-2-plus-cards-and-mermaid) |
| `Image` | [Version 4](ui-catalog-v1/1-the-catalog/version-3-slice-4-version-2-plus-cards-and-m-2.md#version-4-adr-0032-version-3-plus-image) |
| `Code`, `Diff`, `FileCard`, `Terminal`, `PullRequest` | [Version 6: code and files](ui-catalog-v1/version-6-code-and-files/1-the-catalog-continued.md#version-6-code-and-files) |
| `Stack`, `Tabs`, `Accordion`, `Callout`, `Checklist`, `Timeline` | [Version 6: structure and status](ui-catalog-v1/version-6-code-and-files/version-6-code-and-files-4.md#version-6-structure-and-status), and [the checklist](ui-catalog-v1/the-checklist/1-the-catalog-continued.md#the-checklist) of version 8 |
| `Table`, `KeyValue`, `Stats`, `Chart` | [Version 6: data](ui-catalog-v1/version-6-data/1-the-catalog-continued.md#version-6-data) |
| `Gallery`, `LinkPreview`, `Video`, `Audio` | [Version 6: media](ui-catalog-v1/version-6-data/version-6-media.md#version-6-media) |
| A plan, a surface sent again | [The plan](ui-catalog-v1/the-plan/1-the-catalog-continued.md#the-plan), [a surface sent again](ui-catalog-v1/a-surface-sent-again/1-the-catalog-continued.md#a-surface-sent-again) |

The operations in v1's examples and vectors say `"version": "v0.9.1"` and name the v0.9.1 basic catalog. Read them under
v2 with `"version": "1.0"` and the basic catalog id `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`;
nothing else in them changes. Slice S2 moves the vectors the web's tests read onto this page in that spelling.

### Catalog 9

This is catalog 9, the whole document. It is `catalog.json` of version 8
(`web/src/features/chat/lib/a2ui/catalog/catalog.json` at `536b6b1`, digest
`sha256:22c333102bed676791dc9d47f21fc0a39be6e5062ef2c52f5a599ecca1b8341d`) with one line added, `"protocolVersion": "1.0"`.
No component is changed. Slice S2 makes `catalog.json` this block, and adam-rs vendors it as `catalog-v9.json` (adam-rs
ADR 0056, decision 6).

The block `catalog-9` is a file of its own, because it is too long for a page: [`examples/ui-catalog/catalog-9.json`](examples/ui-catalog/catalog-9.json).

It validates against A2UI's `catalog_definition.json` at the pinned commit with no error (*verified 2026-11-19*, Python
`jsonschema` 4.26.0, Draft 2020-12, the schemas of [Verified and unverified](ui-catalog-v2/8-what-the-web-does-with-a-surface/verified-and-unverified-2026-11-19.md#verified-and-unverified-2026-11-19)).

### The numbers of catalog 9

The limits of version 8 stand. They are repeated here because the web's tests read them from this page and compare each
with the constant or the schema the code uses (`page-ties.test.ts`, pointed at this page by slice S2), so a number cannot
change in one place only.

A question's `show` member is a list of **1 to 4** ids, each a string of 1 to 256 characters, of components of the same
surface ([v1's rules](ui-catalog-v1/version-8-a-question-that-shows-what-it-asks/rules-for-what-a-question-shows.md#rules-for-what-a-question-shows)):

| Member | Meaning |
|---|---|
| `show` | A list of **1 to 4** ids of components **of the same surface**, drawn **with the question**, in the order listed, after its words (`question`, `help`) and before its control |

| Limit | Value |
|---|---|
| Ids in the `show` of one question | 1 to 4 |
| Ids in the `show` of all the questions of one `Choices` | at most 8 |

**What may be shown, a closed list of seven components:** `Text`, `Image`, `Mermaid`, `Code`, `Cards`, `Callout` and `Chart`.
None takes an answer, and none holds other components.

| Checklist item member | Meaning |
|---|---|
| item `note` | up to 200 characters (Unicode code points), plain text, drawn under the label (an empty note is no note) |

A surface the web draws is at most **64 KiB** of the operations written as JSON, 65,536 bytes of UTF-8, and **400 components** of the
surface once applied, counting only the operations from its last `createSurface`
([a surface sent again](ui-catalog-v1/a-surface-sent-again/1-the-catalog-continued.md#a-surface-sent-again)).

A plan is announced, politely, after it has changed and has been **quiet for 0.8 s** and at the latest **5 s** after the burst
began. A plan that changes within **1 s** of the client first drawing it is still arriving, and nothing is said
([the plan](ui-catalog-v1/the-plan/1-the-catalog-continued.md#the-plan)).

## More of this page

These sections are on pages of their own:

- [2. Digest, version and the lock](ui-catalog-v2/2-digest-version-and-the-lock/2-digest-version-and-the-lock.md#2-digest-version-and-the-lock)
- [3. From the web to the orchestrator](ui-catalog-v2/2-digest-version-and-the-lock/3-from-the-web-to-the-orchestrator.md#3-from-the-web-to-the-orchestrator)
- [4. In the log](ui-catalog-v2/2-digest-version-and-the-lock/3-from-the-web-to-the-orchestrator-4.md#4-in-the-log)
- [5. To the agent: the extension](ui-catalog-v2/2-digest-version-and-the-lock/5-to-the-agent-the-extension.md#5-to-the-agent-the-extension)
- [6. The refetch](ui-catalog-v2/2-digest-version-and-the-lock/the-forms-catalog-of-an-ask.md#6-the-refetch)
- [7. In AG-UI](ui-catalog-v2/2-digest-version-and-the-lock/7-in-ag-ui.md#7-in-ag-ui)
- [8. What the web does with a surface](ui-catalog-v2/8-what-the-web-does-with-a-surface/8-what-the-web-does-with-a-surface.md#8-what-the-web-does-with-a-surface)
- [9. Surfaces from before the cutover](ui-catalog-v2/8-what-the-web-does-with-a-surface/9-surfaces-from-before-the-cutover.md#9-surfaces-from-before-the-cutover)
- [Out of scope](ui-catalog-v2/8-what-the-web-does-with-a-surface/out-of-scope.md#out-of-scope)
- [Verified and unverified (2026-11-19)](ui-catalog-v2/8-what-the-web-does-with-a-surface/verified-and-unverified-2026-11-19.md#verified-and-unverified-2026-11-19)
