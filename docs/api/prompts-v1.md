# A person's prompt library (v1)

The contract of [ADR 0070](../architecture/09-architecture-decisions.md) for the six `/api/prompts` routes (plan: [ADR 0067](../architecture/09-architecture-decisions.md)). Every server and client agree on what a prompt is, who sees it and the text a filled prompt becomes. It is also served as [MCP prompts](prompts-v1/mcp.md). `orch_core::prompt` and `web/mock/prompts.ts` implement it; the web follows it on the mock only.

A prompt is its owner's. Others read and render it only if the owner shares it with a role; `admin` has no exception ([ADR 0039](../architecture/09-architecture-decisions.md)). The server enforces this.

## Constants

| Name | Value | Unit |
|---|---|---|
| `MAX_PROMPTS` | 100 | per person |
| `MAX_NAME` | 32 | characters |
| `MAX_TITLE` | 120 | scalar values |
| `MAX_DESCRIPTION` | 500 | scalar values |
| `MAX_BODY_BYTES` | 16384 | UTF-8 bytes |
| `MAX_VARIABLES` | 8 | per prompt |
| `MAX_AUDIENCE` | 32 | roles per prompt |
| `MAX_AUDIENCE_VALUE` | 64 | bytes |
| `MAX_RENDERED_BYTES` | 32768 | UTF-8 bytes |
| `MAX_REQUEST_BYTES` | 65536 | bytes |
| `PAGE` | 100 | per list answer |

Pages: [using](prompts-v1/using.md), [fields](prompts-v1/fields.md), [text rules](prompts-v1/text-rules.md), [references](prompts-v1/references.md), [variables](prompts-v1/variables.md), [audience](prompts-v1/audience.md), [answer](prompts-v1/answer.md), [render](prompts-v1/render.md), [errors](prompts-v1/errors.md), [routes](prompts-v1/routes.md), [MCP](prompts-v1/mcp.md), [limits](prompts-v1/limits.md).
