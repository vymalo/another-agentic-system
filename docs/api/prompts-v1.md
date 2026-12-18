# A person's prompt library (v1)

A prompt is a saved, optionally parameterised text a person reuses from the `/` menu, owned by one person and shareable with roles. This page holds the constants; [the scope, status and vectors](prompts-v1/scope.md) say the rest. `orch_core::prompt` (Rust) and `web/mock/prompts.ts` implement it.

## Constants

| Name | Value | Meaning |
|---|---|---|
| `MAX_PROMPTS` | 100 | Most prompts one person holds |
| `MAX_NAME` | 32 | Longest `name`, in characters |
| `MAX_TITLE` | 120 | Longest `title`, in Unicode scalar values |
| `MAX_DESCRIPTION` | 500 | Longest `description`, in Unicode scalar values |
| `MAX_BODY_BYTES` | 16384 | Longest `body`, in UTF-8 bytes |
| `MAX_VARIABLES` | 8 | Most variables of a prompt |
| `MAX_AUDIENCE` | 32 | Most roles a prompt is shared with |
| `MAX_AUDIENCE_VALUE` | 64 | Longest role value, in bytes |
| `MAX_RENDERED_BYTES` | 32768 | Longest rendered text, in UTF-8 bytes |
| `MAX_REQUEST_BYTES` | 65536 | Largest request body |
| `PAGE` | 100 | Most prompts in one `listPrompts` answer |

More: [scope and status](prompts-v1/scope.md), [units](prompts-v1/units.md), [the recipe](prompts-v1/recipe.md), [sharing](prompts-v1/sharing.md), [the fields](prompts-v1/fields.md), [text a person reads](prompts-v1/text.md), [references](prompts-v1/references.md), [variables, audience, answer, render, errors](prompts-v1/the-variables.md#the-variables), [routes and MCP](prompts-v1/the-routes-in-short.md#the-routes-in-short).
