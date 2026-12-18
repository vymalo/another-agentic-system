# Configuration: errors and the schema

Part of [the configuration file](../config.md).

## Every error at once

A YAML syntax error is reported alone. Otherwise the process lists each pass's errors with their key paths, then exits 78. A pass runs only when the one before found none, because a rule cannot be checked on a value that is not there.

1. Shape: unknown or reserved key, wrong type, missing key, value out of range, plain string as a secret.
2. Rules: a URL, a cross-key rule ("both or neither of `threadTools.url` and `secret`"), a secret that cannot be read.
3. The gate against the agents, surfaces and features this build has; then the agents file and the MCP tokens, one at a time.

## The schema

The JSON Schema is generated from the Rust types (`schemars`) and committed as [`config.schema.json`](../config.schema.json). A test fails when they differ. Regenerate with `UPDATE_SCHEMA=1 cargo test -p orch-config --test schema`. Editors can validate against it. An optional key written with nothing after it is a type error.
