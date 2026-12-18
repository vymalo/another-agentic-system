# A2A extension: thread tools (v1): Trying it: The token

Part 2 of [A2A extension: thread tools (v1): Trying it](trying-it.md).

## The token

A JWS in compact form, HS256 (HMAC-SHA-256), three base64url segments without padding.

**Header** (exactly this; any other `alg` or `typ` is refused, `none` included):

```json
{"alg": "HS256", "typ": "JWT", "kid": "<first 16 hex characters of SHA-256(the key)>"}
```

**Claims:**

Next: [part 3](trying-it-3.md).
