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

**The order, and what a refusal leaves behind.** The arguments are read; the name must be a vault name and the
provider one of the three (`invalid`); the **shape** of the value is checked against that provider, in one place
(`orch_ports::check_format`: the prefixes and length the provider issues, no white space, at most 4096 bytes) and a
value that is not shaped like a key of it is `key_malformed`; the provider is then asked **once**, with the key, by the
`KeyProver` port (`key_rejected` when the provider answers that the key is not its own; `unavailable` when it could not
be asked); and **only then** is the vault written (`VaultStore::put`, a new version of the name). A malformed key and a
key the provider rejects both leave the vault exactly as it was — no version is written and no version number is used
up — and both refuse with a sentence that **never quotes the value**. The shape check is a cheap refusal of the obvious
mistake, not a proof: the provider's answer is the proof, and a key that passes the shape is only a candidate until it
answers.

**Codes.** `not_main_caller` (the caller is not the thread's addressed agent: checked before the arguments are read),
`invalid` (a missing, mistyped or unknown member, a name the vault refuses, a provider that is not one of the three),
`key_malformed` (the shape), `key_rejected` (the provider's own no), `unavailable` (the provider could not be asked, the
vault could not keep a proved key, or the call was cut off after 30 seconds: a retry can help). Every failure is a tool
error (`isError: true`), never a protocol error.

**Nothing of the key is kept outside the vault.** No response, no step, no event and no log line holds the value: the
arguments are moved into a buffer that is wiped when the call ends, the material wipes its own copy, and nothing here
formats a value into an error or a log line. `tests/secret_collect_logs.rs` captures every line at TRACE, under the
filter the binary builds, with a canary.

**A second call is a second version.** The tool is not idempotent: calling it again with the same name and key writes
`#v2`, as any other write of a name does, and the versions before it stay readable for 24 hours
(`VaultStore`'s `SUPERSEDED_GRACE`). An agent that is not sure whether its last call landed should read the thread
rather than send the key again.

**Not built here.** The composition root that mounts this tool with a real `KeyProver` (an HTTP adapter that calls each
provider's own read with the key: `GET /v1/models` for an OpenAI-compatible server, `GET /user` for GitHub) is a later
slice: today the port, the refusing `NoKeyProver` and the testkit's fake are what exist, and a deployment that mounts
the tool over `NoKeyProver` refuses every key rather than saving one unproved.
