# Signed turns (v1): the form of a row

Part of [A2A extension: signed turns (v1)](../signed-turns-v1.md); the message is on [the rows page](rows.md).

From adam's ADR 0068 (decisions 2 and 3), **verified 2026-11-27** against adam-rs `origin/main` `6fe56423`:

| Part | Value |
|---|---|
| Signature | `extra_content.adam.turn_signature` of an assistant or tool row. A person's row is chained, not signed |
| Form | Compact JWS with a **detached payload** (RFC 7515 appendix F): `BASE64URL(header)..BASE64URL(signature)` |
| Header | RFC 8785 canonical JSON of `alg` (`EdDSA`), `kid`, `typ` (`adam-turn/v1`), optional `x5c`; nothing else, and any other encoding is refused |
| Payload, never sent | RFC 8785 JSON of `{typ, run, cnv, idx, prv, msg}` |
| `run` | The committing run's UUID text: **the A2A task id** (adam-rs `backend.rs:52`) |
| `cnv`, `idx`, `prv` | base64url (no padding) SHA-256 of the conversation id (or of the run id text if none); the row's position, a u32; the chain hash before the row |
| `msg` | The row as stored, without its `extra_content.adam` member |
| Chain | `h(-1) = SHA-256(JCS({typ: "adam-chain/v1", run, cnv}))`; `h(i) = SHA-256(h(i-1) ‖ SHA-256(JCS(row i)))` over **every** row, a person's included, each with its `adam` member; `prv` of row `i` is `h(i-1)` |
