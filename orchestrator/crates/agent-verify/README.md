# orch-agent-verify

The check of an agent's signature on the agents' listener ([ADR 0126](../../../docs/architecture/09-architecture-decisions.md), decision 3).
An agent that calls the thread tools signs the call with its own leaf, a certificate of kind `agent`. This crate is the layer that checks
it, over the public `adam-request-verify`. The per-thread token stays the capability: the layer answers who calls.

| Item | What |
|---|---|
| `AgentVerify::new(verifier, audience)` | the layer's state: the `Verifier` (its stores are the caller's), and the audience a signature must name |
| `require_agent_signature` | the layer, `axum::middleware::from_fn_with_state(state, require_agent_signature)`. It reads the body (at most `MAX_BODY`, 1 MiB), checks the `Request-Signature` over its hash and passes the same body on. No signature, a bad one, a signer of another kind than `agent`: 401. A store that does not answer: 503 |
| `VerifiedAgent` | an extension of the request that passed: `sub` (`agent:<namespace>/<serviceaccount>`), `name` (`<namespace>/<serviceaccount>`), `kid` |

A deployment that has not set the stores up mounts no layer, and the listener checks the token alone.

```sh
cargo test -p orch-agent-verify
```
