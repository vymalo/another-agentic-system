# Prompt library (v1): scope, status and vectors

Part of [A person's prompt library (v1)](../prompts-v1.md).

- **Status:** contract written 2026-11-15 ([ADR 0067](../../architecture/09-architecture-decisions.md) wave 1, decided by [ADR 0070](../../architecture/09-architecture-decisions.md)). The web has **My prompts** (`/prompts`), the `/` menu with the variables form, and the sharing control, all proven on the mock only. Store tests and shared vectors pass (*verified 2026-11-15*). *Unverified:* a client other than the web's mock.
- **Covers:** `listPrompts`, `createPrompt`, `getPrompt`, `updatePrompt`, `deletePrompt` and `renderPrompt` (`/api/prompts`, in [`chat.cstack`](../../../orchestrator/schema/chat.cstack)). It also holds the rules that make servers and clients agree. They fix what a prompt is, who sees it and the exact text a filled prompt becomes. The same library is served as [MCP prompts](the-routes-in-short.md#the-same-library-as-mcp-prompts). `orch_core::prompt` (Rust) and `web/mock/prompts.ts` implement this page.
- **Vectors:** [`examples/prompts/`](../examples/prompts/): `references.json`, `prompts.json`, `render.json`, `requests.json`. The Rust core, the Rust API and the mock read them, and a test of each holds [the constants](../prompts-v1.md#constants) to the code.
- MUST, SHOULD and MAY are as in RFC 2119.

A prompt is **its owner's**: nobody else reads it unless the owner shares it with a role. The others then read and render it, nothing else. `admin` reads no prompt that is not its own ([ADR 0039](../../architecture/09-architecture-decisions.md)).

