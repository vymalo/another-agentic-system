# AG-UI binding: Reasoning (8 of 10)

[All parts](../reasoning.md)

| `kind` | When | Fields added |
|---|---|---|
| `file` | A file an agent handed over that the artifact store **kept** ([ADR 0032](../../../architecture/09-architecture-decisions.md): the event's `file`) | `href` (relative to the API's origin, the route the **viewer** reads the file by: `/api/threads/<thread>/artifacts/<sha256>` for the owner ([`getArtifact`](../../../../orchestrator/schema/chat.cstack)), and for a reader of a share link the link's own, `/api/shared/<token>/artifacts/<sha256>` signed in ([`getSharedArtifact`](../../../../orchestrator/schema/chat.cstack)) or `/api/public/shared/<token>/artifacts/<sha256>` for anybody ([`getPublicSharedArtifact`](../../../../orchestrator/schema/chat.cstack)), see [Reading a shared thread](../reading-a-shared-thread/reading-a-shared-thread.md#reading-a-shared-thread)), `sha256` (64 lower-case hex digits), `size` (bytes), `filename?` (the agent's name, cleaned; untrusted text), `preview`: `"image"` (png, jpeg, gif, webp, svg: the API serves it inline, an SVG sanitized), `"text"` (`text/plain`, `application/json`) or `null` (an attachment only). `mimeType` is the type the worker **sniffed** |
