# A2A extension: UI catalog (v2): 2. Digest, version and the lock

This page is part of [A2A extension: UI catalog (v2)](../ui-catalog-v2.md).

## 2. Digest, version and the lock

The rule is v1's, over the v2 document:

- `digest = "sha256:" + lowercase hex(SHA-256(UTF-8(canonical(catalog))))`. The canonical form is JSON with object
  keys sorted, no whitespace, strings escaped as `JSON.stringify` and `serde_json` do, and integers in decimal: RFC
  8785 restricted to our inputs. A catalog with a non-ASCII key or a fractional number is refused rather than
  canonicalised, so that the sort order of code points and of UTF-16 units agree. Implementations sort explicitly
  (they do not rely on the order of a map type). `protocolVersion` is a member like the others, so it sorts last.
- **Known-answer vector of v2** (computed 2026-11-19 with the web's own `canonicalJson` and `catalogDigest`,
  `web/src/features/chat/lib/a2ui/catalog/digest.ts` at `536b6b1`, run by Node 22; and again with Python
  `json.dumps(sort_keys=True, separators=(',', ':'), ensure_ascii=False)` and SHA-256, and with `sha256sum` over the
  canonical form; all three agree):

  input

  ```json
  {"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","protocolVersion":"1.0","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}
  ```

  canonical form

  ```json
  {"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"properties":{"component":{"const":"Note"},"text":{"maxLength":10,"type":"string"}},"required":["component","text"],"type":"object"}},"protocolVersion":"1.0"}
  ```

  digest `sha256:9fdab0c5c2094871cfb01d15046f206f3460341960ddcee4767e2bd33ab8e8f8`. It is v1's vector with
  `"protocolVersion": "1.0"` added (v1's is `sha256:a237e931c3a02fc72b214561e3a52d33eaf0e29c9306bbe0ef7b3da238507293`).
  Every implementation (the orchestrator's core, the web, adam-rs) pins it in a test.
- **The digest of catalog 9** is `sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2`, over a
  canonical form of 19,413 bytes (computed the same three ways). Taking `protocolVersion` out of catalog 9 gives back
  catalog 8's digest, `sha256:22c333102bed676791dc9d47f21fc0a39be6e5062ef2c52f5a599ecca1b8341d`; a test can pin both.
- To recompute a vector by hand:

  ::: code-group

  ```sh [sha256sum]
  printf '%s' '<the canonical form above>' | sha256sum
  ```

  ```sh [python3]
  python3 -c 'import json,hashlib,sys; c=json.dumps(json.load(sys.stdin),sort_keys=True,separators=(",",":"),ensure_ascii=False); print("sha256:"+hashlib.sha256(c.encode()).hexdigest())' < catalog.json
  ```

  :::

- `version` is an integer from 1, **bumped by hand on every change** of the catalog. It orders catalogs: the newest is
  the one with the highest `version`. **Version 9 is the first v2 catalog**; versions 1 to 8 are v1 documents and are
  never v2 documents.
- The web keeps `catalog.lock.json`, `{"version": n, "digest": "sha256:…"}`, beside `catalog.json`. A test recomputes
  the digest and fails when the catalog changed without a new lock, and when a lock has a new digest under the same
  version, so a version never names two catalogs. At the cutover the lock is `{"version": 9, "digest":
  "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2"}`.

## 3. From the web to the orchestrator

A run (`POST /agui/agents/{agentId}`, see [`agui.md`](../agui/run-binding.md#run-binding)) may carry the catalog in
`forwardedProps["vymalo.uiCatalog"]`, as in v1, now with the v2 document:

```json
{"vymalo.uiCatalog": {
  "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat",
  "version": 9,
  "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2",
  "catalog": {"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0", "components": {"Text": {}, "Column": {}}}
}}
```

(`components` is shortened here.)

**When the web sends it** is v1's rule: on a run that creates a thread; and on any later run when the thread's
`STATE_SNAPSHOT` has no `uiCatalog`, or the web's own `version` is higher than the thread's, or the versions are equal and
the digests differ. A web of catalog 9 so sends it on the next run of every thread of catalog 8 or lower.

**What the orchestrator checks, before anything is written** (v1's table, with the v2 rules added):

| Rule | Refusal |
|---|---|
| The member is an object of the shape above; `catalog.catalogId` equals `catalogId`; `catalogId` is an absolute https URL of at most 256 bytes; `version` is 1 to 1,000,000; `digest` matches `^sha256:[0-9a-f]{64}$` **and** equals the recomputed digest | 400, naming the rule |
| `catalog.protocolVersion` is the string `"1.0"`, and `catalog` has no member but `catalogId`, `protocolVersion` and `components` | 400, naming the rule |
| The serialised `catalog` is at most 64 KiB | 413 |
| At most 64 components; keys match `^[A-Z][A-Za-z0-9]{0,63}$` and are not `Surface`; nesting at most 32 deep; section 1's rules hold (no `$ref`, ASCII keys, integers only, no `@` property, no top-level `anyOf` or `oneOf`, no `allowedParents` or `allowedChildren`) | 400, naming the rule |
| Each component schema compiles as JSON Schema 2020-12 (no remote resolution) and has `properties.component.const` equal to its key | 400, naming the component |

A v1 document (no `protocolVersion`) is refused with 400. The member is read on every run and applies only when the run
applies an input, as in v1.

*Amended 2026-11-22 (issue #431):* until this date the orchestrator refused none of four rules of section 1 that this
table names: a key that starts with `@`, a top-level `anyOf` or `oneOf`, `allowedParents` or `allowedChildren`, and a
component named `Surface`. The page was right and the check was not, so the check now refuses each with 400, naming the
rule (`orchestrator/crates/core/src/ui_catalog.rs`, `check_envelope` and `check_reserved_keys`). What A2UI v1.0 says
about them is in [Verified and unverified (2026-11-19)](8-what-the-web-does-with-a-surface.md#verified-and-unverified-2026-11-19): a catalog with a
top-level `anyOf` or `oneOf`, or a component named `Surface`, fails its `catalog_definition.json`
(`ComponentDefinition`, and `components.propertyNames`), so it was relayed to agents as a catalog A2UI v1.0 refuses; an
`@` key takes a name A2UI v1.0 reserves for its own members. The composition rules are allowed by A2UI v1.0 and
refused here by ADR 0075, decision 5, which says only that a later version may add them; the reason this change gives
for enforcing the refusal is that the web enforces no composition rule, so a catalog would state a rule nothing
applies. The `@` rule is read as any object key under a component, at any depth, as `$ref` is: no JSON Schema keyword
starts with `@`. The web's catalog breaks none of the four, and adam-rs only reads the catalog it is sent, so no client
sees a change.

## 4. In the log

v1's [section 4](../ui-catalog-v1/4-in-the-log.md#4-in-the-log), unchanged: the `ui_catalog` event (its data the object of section 3),
the ledger (the current catalog and the newest 32 digests seen; a higher `version` becomes current, an older one never
does), and the delivery (**inline** when the input made the catalog current, a **reference** otherwise, **none** without
a catalog).

The `ui_catalog` events of v1 documents stay in the log of a thread from before the cutover, unchanged; a v2 catalog
becomes current over them by the ledger's rule. **Proposed in C0, for S1 to build or amend:** a v1 document is never
delivered to an agent nor served by `get_ui_catalog`. While such a thread's current catalog is still a v1 document (a run
that carried no catalog), the agent is told as for a thread with no catalog, because a v2 reader refuses a v1 document.

## 5. To the agent: the extension

**The card** lists this extension and the A2UI v1.0 extension, the latter with `acceptsInlineCatalogs`:

```json
{"capabilities": {"extensions": [
  {"uri": "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2", "required": false},
  {"uri": "https://a2ui.org/a2a-extension/a2ui/v1.0", "required": false,
   "params": {"supportedCatalogIds": ["https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"],
              "acceptsInlineCatalogs": true}}
]}}
```

The A2UI entry's `params` are the inner `"1.0"` object of A2UI's `agent_capabilities.json` (`supportedCatalogIds`,
`acceptsInlineCatalogs`), never the `{"1.0": {…}}` wrapper (*verified 2026-11-19*).

**Detection.** The orchestrator reads the card on **every send** (never cached; it fails closed). Each extension is spoken
when its URI is listed exactly. `https://agents.vymalo.com/a2a/extensions/ui-catalog/v1` and
`https://a2ui.org/a2a-extension/a2ui/v0.9.1` are no longer detected. Whether the catalog may travel inline is read from
`acceptsInlineCatalogs` in the A2UI v1.0 entry (`false` when absent, as A2UI says).

**The message**, to an agent whose card lists A2UI v1.0:

- `metadata["a2uiRendererCapabilities"] = {"1.0": {"supportedCatalogIds": [...], "inlineCatalogs"?: [...]}}` on every
  message, where `supportedCatalogIds` ends with the basic catalog id
  `https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json`, the only basic id. `a2uiClientCapabilities` is never
  sent, and `a2uiRendererDataModel` is not sent: the web does not implement data-model sync;
- when the card **also** lists `ui-catalog/v2` and the thread has a catalog to deliver:
  - `metadata["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {"catalogId", "version", "digest", "inline"}`,
    where `inline` says whether this message carries the catalog;
  - our `catalogId` **first** in `supportedCatalogIds`, on every such message (not only the one that carries the catalog);
  - `inlineCatalogs: [<the v2 document>]` only when the delivery is inline **and** the agent accepts inline catalogs; if it
    does not, `inline` is `false` and the agent refetches;
- each URI the message activates is in the `A2A-Extensions` header and in `message.extensions`, as ADR 0013 does for A2UI.

```json
{"message": {
  "parts": [{"text": "Which database?"}],
  "extensions": ["https://a2ui.org/a2a-extension/a2ui/v1.0", "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"],
  "metadata": {
    "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2": {
      "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "version": 9,
      "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2", "inline": true},
    "a2uiRendererCapabilities": {"1.0": {
      "supportedCatalogIds": ["https://agents.vymalo.com/a2ui/catalogs/chat",
                              "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"],
      "inlineCatalogs": [{"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0", "components": {"Text": {}}}]}}}}}
```

(`components` is shortened here; the real entry is the whole document.) The `a2uiRendererCapabilities` object, with
catalog 9 inline, validates against A2UI's `renderer_capabilities.json` (*verified 2026-11-19*, as above).

A card without the `ui-catalog/v2` URI gets the basic capabilities only. A card without the A2UI v1.0 URI gets no A2UI
capabilities at all.

**Numbers in the metadata** are v1's note: an A2A server may hold them as doubles, so an agent that recomputes the digest
of a catalog it received writes every whole number as an integer before hashing ([v1](../ui-catalog-v1/4-in-the-log.md#5-to-the-agent-the-extension)).

**What the agent does with it** is v1's: it turns the catalog into model calls, emits surfaces whose `createSurface` names
our `catalogId`, treats the thread's digest as the version of its copy, and never invents a component the catalog lacks.

### No capabilities, no surface

A2UI v1.0's rule, which this extension keeps: **an agent MUST treat a message that carries no
`a2uiRendererCapabilities` entry for `"1.0"` as a turn in which the screen offers no A2UI, and MUST NOT send A2UI parts
(`application/a2ui+json`) in reply to it.** Activating the extension by the header alone offers no catalog, and an entry
keyed for another version is ignored (*verified 2026-11-19*, the extension specification, "Capability scoping").

For an adam agent this means `ask_user`, `show` and the plan tools draw a surface only when the message that started or
resumed the run carried `a2uiRendererCapabilities["1.0"]` and the surface's `catalogId` is among its `supportedCatalogIds`
or its `inlineCatalogs`; otherwise they answer in words (adam-rs ADR 0056, decision 5). A catalog the agent holds from an
earlier message or from `get_ui_catalog` does not offer a surface by itself.

The orchestrator still relays any surface it receives (activation is optional in A2UI; a part is recognised by its media
type), so this rule is the agent's.

### Actions

A person's gesture goes back to the agent as an A2UI v1.0 action, in a data part of media type `application/a2ui+json`
(on the part and in `metadata.mimeType`), on the same A2A task:

```json
{"data": [{"version": "1.0", "action": {
  "name": "answer",
  "surfaceId": "s1",
  "sourceComponentId": "db-form",
  "timestamp": "2026-11-19T10:00:00Z",
  "context": {"answers": [{"id": "db", "values": ["pg"]}]}}}],
 "kind": "data",
 "metadata": {"mimeType": "application/a2ui+json"}}
```

- **Exactly five members:** `name`, `surfaceId`, `sourceComponentId`, `timestamp` (RFC 3339) and `context` (an object).
  A2UI v1.0 also defines an optional `userMessage` and `metadata` on an action; **neither is ever forwarded**. A line an
  agent wrote for a click is put in the message box unsent, never sent as the person's words, inside an action or outside
  it (ADR 0013, rule 7; ADR 0075, decision 4, proposed).
- The limits are v1's: 256 bytes for each of the three strings, 16 KiB for `context` ([`agui.md`](../agui/actions.md#actions)).
- An action on a surface whose operations are not `"1.0"` is refused with **422** before anything is written
  ([section 9](8-what-the-web-does-with-a-surface.md#9-surfaces-from-before-the-cutover)).
- **A Choices answer** keeps v1's `context`, `{answers: [{id, values, other?, text?}], note?}`, in question order
  ([Choices answers](../ui-catalog-v1/4-in-the-log.md#choices-answers), [receiving an answer](../ui-catalog-v1/receiving-an-answer.md#receiving-an-answer)).

### The forms catalog of an ask

v1's [forms catalog](../ui-catalog-v1/4-in-the-log.md#the-forms-catalog-of-an-ask), unchanged in meaning: an agent the addressed agent
asks is sent `{catalogId: <the thread's id>/forms, protocolVersion: "1.0", components: {Choices: <the thread's Choices
schema without show>}}`, with the thread's `version` and its own digest, derived at every send and never recorded. It is a
v2 document, so it carries `protocolVersion` like the thread's.

## 6. The refetch

The agent asks for the thread's current catalog with `get_ui_catalog` on the [thread tools](../thread-tools-v1/the-tools-7.md#get_ui_catalog).
It answers with the v2 document in `catalog`. The tool's own input and output do not change, so `thread-tools` stays v1.

## 7. In AG-UI

v1's [section 7](../ui-catalog-v1/4-in-the-log.md#7-in-ag-ui), unchanged: `ui_catalog` produces no frame, and `STATE_SNAPSHOT` carries
`snapshot.thread.uiCatalog = {catalogId, version, digest}`. The capabilities document lists
`custom["https://agents.vymalo.com/a2a/extensions/ui-catalog/v2"] = {}` and
`custom["https://a2ui.org/a2a-extension/a2ui/v1.0"] = {supportedCatalogIds}` when the live card lists them
([`agui.md`](../agui/reading-a-shared-thread.md#capabilities-document)). The surface travels as before, `ACTIVITY_SNAPSHOT{activityType:
"a2ui-surface", content: {a2ui_operations}}`, its operations as sent, now `"1.0"`.
