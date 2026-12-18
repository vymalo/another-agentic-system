# A2A extension: UI catalog (v2): 2. Digest, version and the lock (1 of 15)

[All parts](../2-digest-version-and-the-lock.md)

## 2. Digest, version and the lock

The rule is v1's, over the v2 document:

- `digest = "sha256:" + lowercase hex(SHA-256(UTF-8(canonical(catalog))))`. The canonical form is JSON with object
  keys sorted, no whitespace, strings escaped as `JSON.stringify` and `serde_json` do, and integers in decimal: RFC
  8785 restricted to our inputs. A catalog with a non-ASCII key or a fractional number is refused rather than
  canonicalised, so that the sort order of code points and of UTF-16 units agree. Implementations sort explicitly
  (they do not rely on the order of a map type). `protocolVersion` is a member like the others, so it sorts last.
- **Known-answer vector of v2** (computed 2026-11-19 with the web's own `canonicalJson` and `catalogDigest`,
  `web/src/features/chat/lib/a2ui/catalog/digest.ts` at `536b6b1`, run by Node 22; and again with Python
  `json.dumps(sort_keys=True, separators=(',', ':'), ensure_ascii=False)` and SHA-256, and with `sha256sum` over the
  canonical form; all three agree):

  input

  ```json
  {"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","protocolVersion":"1.0","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}
  ```
