# A2A extension: UI catalog (v2): 2. Digest, version and the lock (4 of 15)

[All parts](../2-digest-version-and-the-lock.md)

## 3. From the web to the orchestrator

A run (`POST /agui/agents/{agentId}`, see [`agui.md`](../../agui/run-binding/run-binding.md#run-binding)) may carry the catalog in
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
