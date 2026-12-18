# Errors carry no value; removed keys

A `ConfigError` is a key path and an `ErrorKind`. The kind holds only what the program knows without the file. That is a schema bound, a variable name or file path from a reference, or a line and column. `jsonschema`'s `Display` quotes the instance. So it is never used (the instance may be a secret pasted by mistake). A string where a secret goes is "a secret is a reference: `{ env: NAME }` or `{ file: PATH }`". `tests/config.rs::no_error_carries_a_value` feeds a recognisable secret into every kind of mistake and asserts it is in no message.

## Removed keys

 `models.endpoints.<name>.apiKey` and `ORCH_MODEL_API_KEY` (ADR 0123): the model calls carry the person's signed prompt and no key. A document naming it fails with `ErrorKind::Removed`.

