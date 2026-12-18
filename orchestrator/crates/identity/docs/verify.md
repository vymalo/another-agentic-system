# Verifiers and renewal

| Item | What |
|---|---|
| `mint(&key, &claims)`, `Claims`, `Links`, `GithubLink` | the lower level: claims in the contract's order, `Claims::is_well_formed` |
| `issuer.verify_own(token, now)`, `verify_as_issuer(&keys, token, issuer, now)` | the verifier for the orchestrator itself, which signed the assertion and does not know the presenting agent's card URL: the same checks in order, except `aud`. The lease route binds the assertion to the agent by the pseudonym `issuer.subject(agent, owner)` |
| `issuer.renewal(&claims)`, `verify_renewal`, `RenewalClaims`, `mint_renewal` | the lease's renewal handle (draft ADR 0064 amendment): an EdDSA JWS, same keys, `typ` `lease-renewal+jwt`, claims `iss sub thr job caller depth ori iat exp`. Never read as an assertion, nor the reverse. `exp` is the lease's end, no skew |
| `PublicKeys::from_jwks(json)`, `verify(&keys, token, Expect { issuer, audience }, now)` | the reference verifier. Ed25519 keys only (other types are left out); checks in the contract's order; `AssertionError` names the first failure. It does not look at `jti` or `thr`: the agent compares them with the message |
