# A2A extension: thread tools (v1): secret_collect

This page is part of [A2A extension: thread tools (v1)](../thread-tools-v1.md).

## The tools (continued)

### `secret_collect`

*Built 2026-11-29 (ANR-644).* The server side of the owner's ruling of 2026-11-22 (decision row 114): **a pasted key
gets a format check and a test call before it is saved**, and an agent gets only a reference. The client side of the
same ruling is the trusted component `SecretCollect` of
[ADR 0083](../../architecture/09-architecture-decisions.md), which never puts a value in a
data model, so no action context can carry it; this tool is for the case this contract names: an agent was handed a key
and must keep it.

Input:

```json
{"type": "object",
 "properties": {
   "name": {"type": "string", "minLength": 1, "maxLength": 80,
     "description": "The person's own name for the secret: 1 to 80 characters, no '#'."},
   "provider": {"type": "string", "enum": ["anthropic", "github", "openai"]},
   "value": {"type": "string", "minLength": 1, "maxLength": 4096}},
 "required": ["name", "provider", "value"],
 "additionalProperties": false}
```

Output, as `structuredContent` and as the same JSON in one text content:

Next: [part 2](secret-collect-2.md).
