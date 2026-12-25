# Mounted surfaces

Back to [Context and scope](../03-context-and-scope.md).

The chat's protocol is **AG-UI 1.0**, a pure projection of the event log (ADR 0012, [binding](../../api/agui.md)). Each inbound surface is an adapter crate behind a Cargo feature. `ORCH_SURFACES` (default `agui`) says which are mounted.

## Routes

- Since 0.18 the whole chat API is **CrateStack RPC** (ADR 0125): `/rpc/procedure.<name>` sits behind the identity layer (`schema/chat.cstack`, served as five modules). `/public/rpc/procedure.<name>` has the public rate limit and no identity (`schema/public.cstack`).
- Both speak CBOR or JSON. The four AG-UI streams are `application/cbor-seq`.
- Since 0.33 exports, files and downloads are procedures too (ADR 0133): a file is a stream of `FileFrame`, an upload is the argument `data`.
- Plain routes remain for probes, metrics, the OAuth callback, client metadata, the API catalogue, webhooks and `/mcp`.

## Built, planned

- Built: the mechanism; `agui` (run route, connect stream, capabilities); `mcp` (bearer tokens, off unless named); `webhook-generic`, `webhook-github`, `webhook-github-apps` (each person's GitHub App; its events reach the owner's Kombi).
- Planned: `a2a`.

## Origin and reply (design)

Every event would record its **origin**, and a `Reply` goes back where the request came from. Built so far: `user_message` gains `origin: agui | mcp` (ADR 0019); `agui`, the default, is not written. Every log event records an `Actor` (`user`, `agent`, `system`). The only reply channel today is the thread's event log.
