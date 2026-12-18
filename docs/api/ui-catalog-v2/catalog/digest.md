# 2. Digest, version and the lock

The rule is v1's, over the v2 document. `digest = "sha256:" + lowercase hex(SHA-256(UTF-8(canonical(catalog))))`: JSON with sorted object keys, no whitespace, strings escaped as `JSON.stringify` and `serde_json` do, integers in decimal (RFC 8785 restricted to our inputs). A non-ASCII key or a fractional number is refused rather than canonicalised. Implementations sort explicitly. `protocolVersion` is a member like the others and sorts last.

**Known-answer vector of v2** was computed three ways, and all agree. They are the web's `canonicalJson` and `catalogDigest` (`digest.ts` at `536b6b1`, Node 22); Python `json.dumps(sort_keys=True, separators=(',', ':'), ensure_ascii=False)` with SHA-256; `sha256sum` over the canonical form. Input:

```json
{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","protocolVersion":"1.0","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}
```

Canonical form:

```json
{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"properties":{"component":{"const":"Note"},"text":{"maxLength":10,"type":"string"}},"required":["component","text"],"type":"object"}},"protocolVersion":"1.0"}
```

Digest `sha256:9fdab0c5c2094871cfb01d15046f206f3460341960ddcee4767e2bd33ab8e8f8`: v1's vector with `"protocolVersion": "1.0"` added (v1's is `sha256:a237e931c3a02fc72b214561e3a52d33eaf0e29c9306bbe0ef7b3da238507293`). The orchestrator's core, the web and adam-rs each pin it in a test.
