# AG-UI binding: Locale (9 of 14)

[All parts](../locale.md)

| Rule | Refusal |
|---|---|
| the value is an object with exactly `catalogId`, `version`, `digest` and `catalog` | 400 |
| `catalogId` is an absolute `https` URL of printable ASCII, at most 256 bytes; `catalog.catalogId` is the same | 400 |
| `version` is an integer from 1 to 1 000 000 | 400 |
| `digest` is `sha256:` and 64 lowercase hex digits **and is the digest of `catalog`**: SHA-256 over its canonical JSON (keys sorted, no whitespace, strings escaped as `JSON.stringify` does, integers in decimal) | 400 |
| `catalog` is at most 64 KiB serialised | **413** |
| `catalog.protocolVersion` is the string `"1.0"`, and `catalog` has exactly `catalogId`, `protocolVersion` and `components` (no `functions`, no `theme`, no `title`, no `$schema`), one to 64 components named `[A-Z][A-Za-z0-9]{0,63}` and none of them `Surface`, each a JSON object | 400 |
| no `$ref`, `$dynamicRef`, `$id`, `$anchor` or `$schema` anywhere (each schema stands alone; nothing is ever fetched), keys are ASCII, numbers are integers within ±(2^53 − 1), nesting is at most 32 deep | 400 |
| each component schema is valid JSON Schema (draft 2020-12) and says `properties.component.const` is the component's name | 400 |
