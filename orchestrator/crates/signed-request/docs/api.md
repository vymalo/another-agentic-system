

# API at a glance

| Item | What |
|---|---|
| `SigningKey::from_pkcs8_pem(&str)`, `from_seed(&[u8; 32])` | an Ed25519 key. The PEM is a PKCS#8 `PRIVATE KEY` block, version 1 or 2, nothing around it (`openssl genpkey -algorithm ed25519`). `KeyError` names the failed step and shows no byte of the text. `.kid()` (the first 8 bytes of the RFC 9679 thumbprint), `.public_key()`; `Debug` shows the `kid` only |
| `Signer::new(key, audience, ttl_secs)` | the audience the tool server calls itself (1 to 256 bytes of one line) and the object's lifetime (1 to `MAX_TTL_SECS` = 60 s; `DEFAULT_TTL_SECS` = 30). `SignError` for an unmet bound |
| `signer.sign(&Request, iat).await` | the header value at `iat` (whole seconds since the epoch) with a fresh random 16-byte `cti`. `Request { method, path, body, thread: Uuid, owner }`; `Method` is closed: `Post`, `Get`, `Delete`. `SignError` for a path that is not an ASCII path starting with `/` of at most 512 bytes, an owner not 1 to 320 bytes of one line, or an object over `MAX_HEADER_BYTES` (4096); nothing is signed then. `SignError::Cose` if `sign_claims` or the signature fails |
| `sign_with_cti(&Request, iat, cti)` | the same with `cti` given, for the known-answer test. A `cti` used twice is a replay |
| `Signer::check(&Request)` | whether a request is within the limits, without signing |
| constants | `HEADER`, `TYP`, `MAX_TTL_SECS`, `DEFAULT_TTL_SECS`, `MAX_HEADER_BYTES`, `MAX_AUDIENCE_BYTES`, `MAX_PATH_BYTES`, `MAX_OWNER_BYTES`, `CTI_LEN`, `KID_LEN`, `kid_of(&public_key)` |

Next: [the receiving side](verify.md).
