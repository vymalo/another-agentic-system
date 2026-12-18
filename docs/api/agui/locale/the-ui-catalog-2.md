# AG-UI binding: Locale (8 of 14)

[All parts](../locale.md)

```json
{"forwardedProps": {"vymalo.uiCatalog": {
  "catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "version": 9,
  "digest": "sha256:5f174ee91c50759d59a0d7e91e3a1dc2e7c110b82ee91d858f4a23a944ed72b2",
  "catalog": {"catalogId": "https://agents.vymalo.com/a2ui/catalogs/chat", "protocolVersion": "1.0",
              "components": {"Text": {…}, "Column": {…}}}}}}
```

**When a screen sends it.** On the run that creates a thread, and on any later run when the thread's
`STATE_SNAPSHOT` has no `thread.uiCatalog`, or the screen's `version` is higher, or it is the same `version` with
another `digest`. A screen older than the thread sends nothing (or may send its own: an older version is recorded
and never becomes current).

**What the orchestrator checks**, before anything is written (a refusal is a problem before the stream, and nothing
was created or sent):
