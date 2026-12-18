# Signed turns (v1): the card

Part of [A2A extension: signed turns (v1)](../signed-turns-v1.md).

The agent lists the URI only when its deployment turns signed turns on. The `params` are **this page's proposal**, since adam has not built its card entry. They use adam's own `KeySet` JWKS form (`to_jwks` in `crates/adam-core/src/turn/key_set.rs`), so its output is the entry as it is:

```json
{"uri": "https://agents.vymalo.com/a2a/extensions/signed-turns/v1", "required": false,
 "params": {"keys": [{"kty": "OKP", "crv": "Ed25519", "kid": "vault:turn-key#v2", "x": "<public key>"}],
            "revoked": ["vault:turn-key#v1"]}}
```

- `keys`: Ed25519 public keys (RFC 7517); a member `d` makes the set invalid. Each `kid` is `vault:<name>#v<n>` (adam ADR 0068, decision 7; [ADR 0083](../../architecture/09-architecture-decisions.md)'s form), **or the RFC 7638 thumbprint when `TURN_SIGNING_KEY_ID` is unset**. In a rotation the set holds the previous version too, so older rows verify.
- `revoked`: ids no longer accepted. A row signed by one is refused wherever it appears.
- **A run certificate is outside v1.** v1 looks the `kid` up in this set and **does not trust `x5c`**. A row whose `kid` is not in the set is refused `unknown_key`. Verifying certificates is [ADR 0111](../../architecture/09-architecture-decisions.md) open question 4.
- The orchestrator reads the card live on every send and never caches the set. A card whose `params` have another shape is "not listed". A deployment may pin the keys in configuration (ADR 0111 question 2); a pinned set wins.
