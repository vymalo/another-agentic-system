# Identity (v1): keys, refusals and security

Part of [A2A extension: identity (v1)](../person-v1.md).

## The keys

`GET {iss}/identity/v1/jwks.json` answers `200` with a JWK set (`application/jwk-set+json`), each key `{"kty":"OKP","crv":"Ed25519","x":…,"kid":…,"alg":"EdDSA","use":"sig"}`. No token is needed. The `Host` must be one the thread-tools surface accepts, else `421`. The answer carries `Cache-Control: public, max-age=300`.

Only the current key signs; every key in `person.signing.keys` is published. To rotate, add the new key and make it current, then drop the old one after the longest assertion it signed has expired. These are not the HMAC key of the thread-tools token, which never leaves the orchestrator and is refused as `person.subjectKey`. The section needs `threadTools.url` and `threadTools.secret`, since the keys are served on that surface.
