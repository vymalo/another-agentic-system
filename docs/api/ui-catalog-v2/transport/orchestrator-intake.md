# 3. From the web to the orchestrator

A run (`POST /agui/agents/{agentId}`, [run binding](../../agui/run/request.md)) may carry the catalog in `forwardedProps["vymalo.uiCatalog"]`, as in v1, now with the v2 document:

```json
{"vymalo.uiCatalog": {
  "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat",
  "version": 9,
  "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2",
  "catalog": {"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0", "components": {"Text": {}, "Column": {}}}
}}
```

(`components` is shortened.) **When the web sends it** is v1's rule. It sends on a run that creates a thread. It sends on a later run in three cases. The thread's `STATE_SNAPSHOT` has no `uiCatalog`. The web's `version` is higher. Or the versions are equal and the digests differ. A web of catalog 9 so sends it on the next run of every thread of catalog 8 or lower. A v1 document (no `protocolVersion`) is refused with 400. The member is read on every run and applies only when the run applies an input.
