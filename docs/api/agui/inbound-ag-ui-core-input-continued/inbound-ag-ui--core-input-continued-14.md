# AG-UI binding: Inbound: AG-UI → core input (continued) (14 of 15)

[All parts](../inbound-ag-ui-core-input-continued.md)

A client that is not listed, and a deployment that lists none, is never refused. The binding is recomputed for its envelope too. An envelope that is not the request's (or whose binding cannot be computed) is **dropped**, and the message is served as one without it. **The agent is never sent an envelope without its binding**. A binding over 1 KiB (an unknown `resume` `interruptId` can make one) is a **400** with nothing written. A client that is listed in `auth.signingClients` **must send the envelope**: the orchestrator signs nothing. So a listed client that does not send one is refused (the web client is not listed by default)

| `RunAgentInput` / request | Core effect |
|---|---|
| `forwardedProps["vymalo.uiCatalog"]` (ADR 0023) on a run | The screen's component catalog, `{catalogId, version, digest, catalog}`: read on every run, refused (400, 413) when it breaks a rule, and applied only when the run applies an input (a message, an answer or an action). It is recorded as a `ui_catalog` event first in that input's commit when its digest is new to the thread. See [The UI catalog](../locale/commands-3.md#the-ui-catalog) |
