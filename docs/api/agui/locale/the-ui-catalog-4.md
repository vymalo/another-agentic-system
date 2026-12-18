# AG-UI binding: Locale (10 of 14)

[All parts](../locale.md)

The known-answer vector of the digest, pinned in the orchestrator's, the web's and adam-rs's tests: the catalog
`{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","protocolVersion":"1.0","components":{"Note":{"type":"object","properties":{"component":{"const":"Note"},"text":{"type":"string","maxLength":10}},"required":["component","text"]}}}`
has the canonical form
`{"catalogId":"https://agents.vymalo.com/a2ui/catalogs/test","components":{"Note":{"properties":{"component":{"const":"Note"},"text":{"maxLength":10,"type":"string"}},"required":["component","text"],"type":"object"}},"protocolVersion":"1.0"}`
and the digest `sha256:9fdab0c5c2094871cfb01d15046f206f3460341960ddcee4767e2bd33ab8e8f8`; taking `protocolVersion` out of it
gives back v1's vector, `sha256:a237e931c3a02fc72b214561e3a52d33eaf0e29c9306bbe0ef7b3da238507293` (*verified 2026-11-19*,
computed three ways: the web's `canonicalJson` and `catalogDigest`, Python
`json.dumps(..., sort_keys=True, separators=(",", ":"), ensure_ascii=False)` with `hashlib.sha256`, and `sha256sum` over the
canonical form).
