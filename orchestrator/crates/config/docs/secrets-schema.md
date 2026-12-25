# Secrets and the JSON Schema

## Secrets

`SecretRef` is `{ env: NAME }` or `{ file: PATH }` and nothing else. The file holds nothing more. `validate` resolves them through `Resolve`. An unset or blank variable is an error. So is a file that cannot be read, is empty or is over 64 KiB. The error names the key and the variable or path. A `{ file }` loses one trailing newline.

A resolved `Secret` keeps its reference beside its value, and every `Debug` of it, of `Secrets` and of `Validated` prints the reference. The webhook secrets of a role that serves no routes are not resolved.

## Keys that are their own

`person.subjectKey`, `push.addressKey`, `signup.hook.secret` and each `person.agents.<id>.leaseKey` must differ from every other secret of the file. The check runs once every secret is resolved. It compares values, names both keys and prints neither. It leaves out URLs and CA certificates. `tests/distinct_secrets.rs` holds it.

## The schema

`schemars` generates it from the types; it is committed at [`docs/api/config.schema.json`](../../../../docs/api/config.schema.json). Every object has `additionalProperties: false`, and a key's doc comment is its description. A test compares the generated schema to the file and fails on any difference. Regenerate with `UPDATE_SCHEMA=1 cargo test -p orch-config --test schema` and review the diff.

The same test lists the schema's secret fields and asserts they are the thirty-four the contract names:

- the eight of ADR 0034 and the two S3 credentials (ADR 0032);
- those of `sharing`, `toolServers`, `secrets.pg.keys` and `database.directUrl`;
- `toolServers[].signing.key` (ADR 0080);
- `server.internal.token`, `.agents`, `.injector` (ADR 0084), `.meter` (ADR 0108), `.eraser`, `.blocker`, `.reportReader` and `secrets.openbao.token`;
- `person.subjectKey`, `person.signing.keys[].key`, `person.agents.<id>.leaseKey`, `links.github.clientSecret` (ADR 0064).

It also asserts the `ui` section reaches no secret reference.
