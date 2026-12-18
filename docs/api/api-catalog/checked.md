# API catalogue: what was checked

Part of [the API catalogue](../api-catalog.md). All *verified* 2026-12-01 against the RFC text.

| Fact | Source |
|---|---|
| `GET` returns the catalogue; `HEAD` returns a `Link` header with `api-catalog` | RFC 9727 section 2 |
| The type MUST be `application/linkset+json` and SHOULD carry the profile `https://www.rfc-editor.org/info/rfc9727` | RFC 9727 section 4.2 |
| `service-desc`, `service-doc`, `service-meta`, `status` are the relations of the RFC's example (defined in RFC 8631, which was not read) | RFC 9727 appendix A.1 |
| `linkset` is the only top member; every relation is an array; `anchor` SHOULD NOT be relative; a target MUST have `href` | RFC 9264 sections 4.2.1 to 4.2.3 |
| RFC 9727's example (section 5.1) writes `api-catalog` as a string; RFC 9264 requires an array. This orchestrator follows RFC 9264 | RFC 9727 section 5.1, RFC 9264 section 4.2.2 |
| The RFC asks for no `Link` on `GET`, no `Cache-Control`, no `ETag`: these are this orchestrator's choice | RFC 9727 sections 2 to 5 |
