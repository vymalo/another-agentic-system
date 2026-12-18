# Thread tools: token reading rules

Part of [verifying the token](token-verification.md).

Reading rules the tests pin:

- base64url is the strict unpadded alphabet: no padded token, standard alphabet or non-canonical trailing bits.
- the header holds exactly `alg`, `typ`, `kid`, and the claims exactly the ten above.
- `ask:<n>` has n from 1 with no leading zero and depth at least 1; `job` is at least 1.
- `agt` and `jti` are 1 to 256 bytes, and `exp` is not before `iat`.
- a token is read from 30 seconds before `iat` to 29 seconds after `exp`, and refused at 30.
