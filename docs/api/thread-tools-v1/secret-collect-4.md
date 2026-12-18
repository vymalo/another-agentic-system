# A2A extension: thread tools (v1): secret_collect, part 4

Part 4 of [A2A extension: thread tools (v1): secret_collect](secret-collect.md).

**Codes.** `not_main_caller` (the caller is not the thread's addressed agent: checked before the arguments are read),
`invalid` (a missing, mistyped or unknown member, a name the vault refuses, a provider that is not one of the three),
`key_malformed` (the shape), `key_rejected` (the provider's own no), `unavailable` (the provider could not be asked, the
vault could not keep a proved key, or the call was cut off after 30 seconds: a retry can help). Every failure is a tool
error (`isError: true`), never a protocol error.

**Nothing of the key is kept outside the vault.** No response, no step, no event and no log line holds the value: the
arguments are moved into a buffer that is wiped when the call ends, the material wipes its own copy, and nothing here
formats a value into an error or a log line. `tests/secret_collect_logs.rs` captures every line at TRACE, under the
filter the binary builds, with a canary.

Next: [part 5](secret-collect-5.md).
