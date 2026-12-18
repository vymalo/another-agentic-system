# 2. Digest, version and the lock

- `digest = "sha256:" + lowercase hex(SHA-256(UTF-8(canonical(catalog))))`. The canonical form is JSON with sorted object keys, no whitespace, strings escaped as `JSON.stringify` and `serde_json` do, integers in decimal. This is RFC 8785 restricted to our inputs. A catalog with a non-ASCII key or a fractional number is refused, so that code-point and UTF-16 sort orders agree. Implementations sort explicitly.
- **Known-answer vector** (Python `json.dumps(sort_keys=True, separators=(',', ':'), ensure_ascii=False)`, SHA-256). Input:
  `{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}`
  Canonical form:
  `{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"properties":{"component":{"const":"Note"},"text":{"maxLength":10,"type":"string"}},"required":["component","text"],"type":"object"}}}`
  Digest `sha256:a237e931c3a02fc72b214561e3a52d33eaf0e29c9306bbe0ef7b3da238507293`. The orchestrator's core, the web and adam-rs each pin it in a test.
- `version` is an integer from 1, **bumped by hand on every change**. The newest catalog has the highest.
- The web keeps `catalog.lock.json`, `{"version": n, "digest": "sha256:…"}`, beside `catalog.json`. A test recomputes the digest and fails when the catalog changed without a new lock. It also fails when a lock has a new digest under the same version. So a version never names two catalogs.
