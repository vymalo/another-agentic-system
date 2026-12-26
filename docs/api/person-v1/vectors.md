# Identity (v1): known-answer vectors

Part of [A2A extension: identity (v1)](../person-v1.md). The keys here are made up for the tests. The Ed25519 seeds are the bytes 0 to 31 (`k1`) and 32 to 63 (`k0`). The subject key is `test-only-subject-key-0123456789abcdef`. The issuer is `https://orchestrator.example.test`, the audience is `https://coder.example.test/.well-known/agent-card.json`, the thread is `4fbcd5b6-5c1e-4d57-9b1e-0a6f4a9d2c11`, `job` is 3, `iat` is 1800000000 and the lifetime is 300 seconds.

The pseudonym of the owner `ada` for the agent `coder`:

```text
eS0NJsWmblsDIjjX9E61HizRvt6CSp6neMmNVf7ZraQ
```

The keys, with `k1` current:

```json
{"keys":[{"kty":"OKP","crv":"Ed25519","x":"A6EHv_POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg","kid":"k1","alg":"EdDSA","use":"sig"},{"kty":"OKP","crv":"Ed25519","x":"Kay64UG8yvCyLhqU000LxzYeUm0L_hLIl5S8kyKWbdc","kid":"k0","alg":"EdDSA","use":"sig"}]}
```

Tokens: [the main caller](vectors-main.md), [an asked agent](vectors-asked.md), [a message of a project](vectors-project.md). The tests `crates/identity/tests/vectors.rs` check these exact strings.
