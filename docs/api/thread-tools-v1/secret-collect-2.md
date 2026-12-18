# A2A extension: thread tools (v1): secret_collect, part 2

Part 2 of [A2A extension: thread tools (v1): secret_collect](secret-collect.md).

```json
{"type": "object",
 "properties": {
   "name": {"type": "string"},
   "version": {"type": "integer", "minimum": 1},
   "where": {"type": "string", "description": "The reference a configuration names: vault:<name>#v<n>."}},
 "required": ["name", "version", "where"],
 "additionalProperties": false}
```

For example `{"name": "prod key", "version": 1, "where": "vault:prod key#v1"}`: `where` is the reference of
[ADR 0083](../../architecture/09-architecture-decisions.md)'s amendment, which the agent
may write into a configuration (as `secretRef` or `signingSecretRef`); the key itself is in no member, ever.

Next: [part 3](secret-collect-3.md).
