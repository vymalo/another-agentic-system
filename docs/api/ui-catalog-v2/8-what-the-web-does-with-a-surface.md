# A2A extension: UI catalog (v2): 8. What the web does with a surface

This page is part of [A2A extension: UI catalog (v2)](../ui-catalog-v2.md).

## 8. What the web does with a surface

v1's [section 8](../ui-catalog-v1/4-in-the-log.md#8-what-the-web-does-with-a-surface), with A2UI v1.0 underneath. Slice S2 builds it.

1. The surface's catalog is its `createSurface.catalogId`. A2UI v1.0 makes `catalogId` optional (a component then
   names its catalog with `@catalogId`); a surface that mixes catalogs is [out of scope](#out-of-scope). **A
   `createSurface` that names no `catalogId` is refused, rule `catalog`** (S2's settlement, 2026-11-20): this app
   draws one catalog per surface, and a surface that names none cannot be checked against one. v1's reading of no id
   as the basic catalog goes with the cutover.
2. **Ours.** Every component is a key of the web's catalog, and each instance is validated against its schema and v1's
   rules (uniqueness, URLs, files of the thread, the rules JSON Schema cannot say, plans).
3. **Ours, but the component is not known here**, and the thread's version is higher than the web's: the visible
   placeholder "This part of the answer needs a newer version of the app", with a reload button.
4. **The basic catalog id** `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`: the basic vocabulary the
   web draws, and our components refused there.
5. **Any other `catalogId`**: refused, rule `catalog`.
6. **A schema violation**: refused, rule `schema`, naming the component's id and the first error path.

What A2UI v1.0 adds to the checks (ADR 0075, decision 6): every message's `version` is `"1.0"`; bindings are
`{"@path": …}` and calls `{"@call": …}`, with a plain `path` in ChildList templates; `@accessibility`, `@checks`,
`@catalogId` and `@metadata` only at a component's root, and a single-`@` key refused elsewhere; a `TextField` without
`value` refused; `theme` on `createSurface` refused; `components` and `dataModel` inline in `createSurface` read; a second
`createSurface` for a live `surfaceId` refused; an `updateDataModel` without `value` refused, and `null` deleting.
`callRendererFunction` and `agentFunctionResponse` are refused as unknown operations. The limits and ADR 0013's rules 1 to
7 stand.

## 9. Surfaces from before the cutover

The owner's decision (2026-11-19, ADR 0075 decisions 4 and 6). A thread from before the cutover keeps its v0.9.1
surfaces in the log, and nothing is migrated:

- **Not drawn.** A surface whose operations are not `"1.0"` is shown as a card that says it was made by an earlier version
  of the app, with its operations folded and no live control.
- **Its actions refused.** An action on such a surface is refused with **422**, before anything is written.
- The agents' words in the thread are untouched, and its v1 catalogs stay in its log ([section 4](2-digest-version-and-the-lock.md#4-in-the-log)).

R1 is the first release, so no released thread is affected; a thread from a test deployment shows the card.

## Out of scope

Not in this version of the extension (ADR 0075, decision 8, and the epic's *Out of scope*). A later ADR adds each.

| What | Why it waits |
|---|---|
| The function-call messages: `callRendererFunction` / `rendererFunctionResponse`, `callAgentFunction` / `agentFunctionResponse` | No component of catalog 9 needs one; the catalog declares no function. The orchestrator refuses them as unknown operations, and the web sends no `callAgentFunction` |
| Data-model sync (`a2uiRendererDataModel`, `sendDataModel`) | The web does not implement it; it is never sent |
| Multi-catalog surfaces (a component whose `@catalogId` names another catalog than the surface's) | One catalog per surface, as in v1 |
| Catalog `functions`, `instructions`, `theme`, and the composition rules `allowedParents` and `allowedChildren` | Refused in the document ([section 1](../ui-catalog-v2.md#1-the-document)); look and feel belongs to the client, and A2UI v1.0 removed `theme` |
| An agent writing inline `createSurface` (`components`, `dataModel` in it) | The web reads it; adam writes `[createSurface, updateComponents]` |

## Verified and unverified (2026-11-19)

*Verified 2026-11-19*, from the raw files of <https://github.com/a2ui-project/a2ui> at commit
**`b4f91c26fcf62abc0720c21a65840220941d0a3f`**, fetched that day from `raw.githubusercontent.com`:

| File | SHA-256 |
|---|---|
| `specification/v1_0/json/agent_to_renderer.json` | `2f575f783fdda0e4d175fe5d331661655e4a4901613262322792dae7e823761d` |
| `specification/v1_0/json/renderer_to_agent.json` | `58ecde02101f0f37566b5e238dc6ef6af628c3ff312fce0e17ab7670b7215465` |
| `specification/v1_0/json/catalog_definition.json` | `836a48b2deb7ae76c3b68cb4e79c2faa24cba36d4d5396474894796797364d44` |
| `specification/v1_0/json/common_types.json` | `c4e78305b1de73eecb37f8179ba169730250611703683af291b18135a6430dc` |
| `specification/v1_0/json/agent_capabilities.json` | `6a4282dfb26af95a73d960572a31b91c5d5c89d1f9e54cbb8d24c599afcbc3a2` |
| `specification/v1_0/json/renderer_capabilities.json` | `3ebd2889764d892df16d034643ecd9e3a3fc02f298fa05577b95d9e287e703de` |
| `specification/v1_0/json/agent_to_renderer_list.json` | `3d3fef882fe5cc22932d3a91713defaeeb329126200954c06bf9f2c56df51c56` |
| `specification/v1_0/json/renderer_to_agent_list.json` | `98899d7d16222207af3bfd9aab12aa7b8f68dc8b5267dcf76d867236235ec5d8` |
| `specification/v1_0/extensions/a2a/docs/a2ui_extension_specification.md` | `20edcde54f549942d673e988a2c4843f1965df974c1e2ee4db02b036c8fcd13c` |
| `catalogs/basic/v1/catalog.json` | `d4ce11f8fff2da8d5fd0b2793db524f6aa7eef541eefb6fe2b71f0efc17cbfa9` |

The first two hashes are the ones ADR 0075 quotes. What they say:

- **The envelope.** Every agent-to-renderer message and every action has `"version": {"const": "1.0"}`. The operations
  are `createSurface`, `updateComponents`, `updateDataModel`, `deleteSurface`, `callRendererFunction` and
  `agentFunctionResponse`. `createSurface` requires only `surfaceId`; `catalogId`, `components`, `dataModel`,
  `sendDataModel` and `metadata` are optional, and there is no `theme`. `updateDataModel` requires `value`
  (`agent_to_renderer.json`).
- **A component** is `ComponentCommon` (`id` required; `@catalogId`, `@accessibility`, `@metadata`) with the catalog's
  schema and `unevaluatedProperties: false`; its `component` is never `Surface` (`agent_to_renderer.json`,
  `common_types.json`).
- **An action** has `name`, `surfaceId`, `sourceComponentId`, `timestamp` (`date-time`) and `context` (an object), all
  required, and optional `userMessage` and `metadata`; the message has exactly two members, `version` and one of `action`,
  `callAgentFunction`, `rendererFunctionResponse` or `error` (`renderer_to_agent.json`).
- **A catalog** is `{catalogId}` required, with optional `protocolVersion` (default `"0.9"`), `components`, `functions`,
  `$defs`, `$schema`, `$id`, `title`, `description`, `metadata` and `instructions`, and nothing else. A component may not
  be named `Surface`, and its definition may carry `allowedParents`, `allowedChildren` and `metadata`, and no top-level
  `anyOf` or `oneOf` (`catalog_definition.json`).
- **Capabilities.** The renderer's are `{"1.0": {supportedCatalogIds (required), inlineCatalogs?}}`, each inline catalog
  a catalog definition (`renderer_capabilities.json`); the agent's are `{"1.0": {supportedCatalogIds?,
  acceptsInlineCatalogs? (default false)}}` (`agent_capabilities.json`).
- **The basic catalog** has `"catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"` and
  `"protocolVersion": "1.0"` (`catalogs/basic/v1/catalog.json`). The id is not a resolvable URL: a fetch of that path
  in the repository answers 404, as the schema says an id need not resolve.
- **The A2A binding** (the extension specification, the same text as
  <https://a2ui.org/specification/v1.0-a2ui-extension-specification/>, read 2026-11-19): the URI
  `https://a2ui.org/a2a-extension/a2ui/v1.0`; the card's `params` are the inner `1.0` object; the capabilities are
  `message.metadata["a2uiRendererCapabilities"]`, scoped to the message's turn, and the rule quoted in
  [No capabilities, no surface](2-digest-version-and-the-lock.md#no-capabilities-no-surface); a data part carries `metadata.mimeType =
  "application/a2ui+json"` and a `data` that MUST be an array of messages, processed in order, a failing message not
  stopping the rest; an action travels the same way.
- **Catalogs for 1.0 MUST declare `"protocolVersion": "1.0"`, and a v0.9 catalog cannot be used by a 1.0 runtime**; the `@`
  prefix is reserved; names follow UAX #31 (`specification/v1_0/docs/evolution_guide.md`). Every property name of
  catalog 9 is an ASCII letter followed by ASCII letters, digits or `_`, so it meets UAX #31.
- The specification is stable: "Breaking changes go into a future major version" (`specification/v1_0/README.md`).
- **Checked by running them:** catalog 9 against `catalog_definition.json`, the capabilities of [section 5](2-digest-version-and-the-lock.md#5-to-the-agent-the-extension)
  with catalog 9 inline against `renderer_capabilities.json`, and the card's `params` against
  `agent_capabilities.json#/properties/1.0`, each with no error (Python `jsonschema` 4.26.0 with the schemas above in a
  local registry).

*Unverified:*

- whether A2UI's SDKs read the `A2A-Extensions` header the orchestrator sends, besides the `X-A2A-Extensions` of the
  specification's examples; both `message.extensions` and the header are sent, and adam-rs reads the card and the
  metadata, not the header;
- whether an A2A 1.0 agent puts the media type in `Part.mediaType` or in `metadata.mimeType`: both are read and both
  are written, as in v1 ([`agui.md`](../agui/a2ui-generative-ui.md#a2ui-generative-ui));
- that the pinned `@assistant-ui/react-generative-ui` draws a lowered v1.0 surface: no release read the released `"1.0"`
  on 2026-11-19 (ADR 0075, decision 6), so S2 lowers it and checks npm again.

The schemas are Apache-2.0 (the repository's `LICENSE`); nothing of them is copied into this page.
