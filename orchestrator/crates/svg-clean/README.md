# orch-svg-clean

A pure, allow-list sanitizer for SVG: what an agent's image may keep to be served inline. No I/O, no async, one dependency (`quick-xml`, already in the lock file through the S3 store's `object_store`).

A pure helper of the artifact path ([ADR 0032](../../../docs/architecture/09-architecture-decisions.md), decision 9). A browser runs the script an SVG holds when the document opens as a page. So [`orch-api`](../api/README.md) passes an SVG through `clean` before serving it inline. A download is the original bytes as an attachment, and the web draws a file only as `<img src>`, where an SVG runs no script and loads no subresource. This is the layer under both.

| Item | What |
|---|---|
| `clean(&[u8]) -> Result<Vec<u8>, SvgError>` | reads the SVG as XML and writes it again from what the lists allow and nothing else. Stable: `clean(clean(x)) == clean(x)` |
| `SvgError` | `Malformed` (not well-formed XML, not UTF-8, a duplicate attribute), `TooDeep` (over `MAX_DEPTH`, 64), `NotSvg` (no keepable `svg` root). The caller does not serve such a file inline |
| `ELEMENTS`, `ATTRIBUTES`, `MAX_DEPTH` | the allow-lists and bound, public so a test can check an output against them |

- [What is kept and dropped](docs/rules.md), [text](docs/text.md)
- [Tests](docs/tests.md)
