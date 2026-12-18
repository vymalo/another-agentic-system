# The vendored schema

| | |
|---|---|
| File | [`schema/ag-ui-1.0.schema.json`](../schema/ag-ui-1.0.schema.json), byte for byte as served |
| Source | https://ag-ui.com/spec/1.0/schema.json (a 301 to https://docs.ag-ui.com/spec/1.0/schema.json; both serve the same file) |
| Fetched | 2026-09-29 |
| sha256 | `4b5c93226838a0e72d88e6c5df20633c686c49fcb75d9be2815c6cbf9e48e71a` |
| `$id` | `https://ag-ui.com/spec/1.0/schema.json` (JSON Schema 2020-12, 98 definitions, 31 event types) |
| Status | verified 2026-09-29: fetched from the source URL and identical to the copy in the research download of the same day |

The spec's page says the address serves the file with no redirect; today it answers 301. Fetch with `curl -L`.

**To update:** fetch the new file, replace it, and put its sha256 and the date here in the same commit (the test `docs_record_the_sha256_of_the_vendored_schema` fails otherwise). Review the type changes the diff calls for. A new spec version is a new file (`ag-ui-1.1.schema.json`), not an edit.
