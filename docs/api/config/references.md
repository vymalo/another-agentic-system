# Configuration: secrets, URLs and prompts

Part of [the configuration file](../config.md).

## A secret is a reference, never a value

`{ env: NAME }` (set and not empty) or `{ file: /run/secrets/name }` (read at startup, at most 64 KiB, one trailing newline cut). A plain string where a secret goes is exit 78: `a secret is a reference: { env: NAME } or { file: PATH }`.

## A URL may be a reference too

`models.endpoints.<name>.baseUrl` is text, `{ env }` or `{ file }`. The value read is checked as a written one is (`http` or `https`, a host). A URL is **not one of the fifteen secrets** ([ADR 0034](../../architecture/09-architecture-decisions.md)): `--print-config` shows the reference, and a log names the reference, not the address. `ORCH_MODEL_BASE_URL` stays text.

## A prompt is read once, at startup

`tasks.<task>.system` is `{ inline: TEXT }` or `{ file: PATH }` (UTF-8). Trimmed, it is 1 to 4096 bytes, else exit 78 naming the key and the file, never the text. A change needs a restart. `--print-config` shows the reference, not the text.
