# Frames: artifacts, surfaces and actions

| Log event | Context | Frames |
|---|---|---|
| `artifact{name, mimeType?, uri?, text?, file?}` | | `ACTIVITY_SNAPSHOT{messageId:"evt-n", activityType:"vymalo.artifact", content:{kind, name, mimeType?, uri?, text?, …the fields of its kind}, subagentRunId}`. A kept file (`file`, ADR 0032) is `kind:"file"` with `href`, `sha256`, `size`, `filename?`, `preview`; no bytes ([typed artifacts](../steps/typed-artifacts.md)) |
| `ui_surface{operations}`  | | Per surface the payload touches: `ACTIVITY_SNAPSHOT{messageId:"a2ui-<seq of the creating event>", activityType:"a2ui-surface", replace:true, content:{a2ui_operations:[every operation of that surface so far, as sent]}, subagentRunId}`. The **whole surface** each time, so the last snapshot renders it live, on replay and in history ([surfaces](../a2ui/surfaces.md)) |
| `ui_action{surfaceId, name, sourceComponentId, context, version, runId?}` | | Opens a run if none is open (`runId` of the event, else `run-<seq>`; `STATE_SNAPSHOT` `queued`); `ACTIVITY_SNAPSHOT{messageId:"evt-n", activityType:"vymalo.action", content:{surfaceId, name, sourceComponentId, context}, metadata:{"vymalo.actor"}}`. Nothing in the transcript: no text triad |
| `ui_catalog{catalogId, version, digest, catalog}` | | **No frame**, and no resume point of its own (a log ending in it gets an `id:` alone, [head marker](../connect/head-marker.md)). Every later `STATE_SNAPSHOT` says the current catalog (the highest version recorded) in `thread.uiCatalog` ([catalog](../props/ui-catalog.md)) |
