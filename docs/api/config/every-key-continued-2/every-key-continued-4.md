# The orchestrator's configuration file: Every key (continued) (4 of 16)

[All parts](../every-key-continued-2.md)

**auth.signingClients (more):** `prompt_signature_invalid` for a missing or malformed one, a `p` that is not the request's, or an `iat` more than 60 s ahead. `prompt_signature_expired` for an `iat` more than 300 s old. An attach, a cancel and an A2UI action are never checked. No cryptography happens there; the rule that a `production` profile refuses an empty list is not built yet. A list that names a client needs `server.publicOrigin`. **A listed client must send the envelope** in `Prompt-User-Signature`, since the orchestrator signs nothing. The default configuration lists none, and the web client sends none yet, so it is not listed)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `artifacts` | the artifact store ([ADR 0032](../../../architecture/09-architecture-decisions.md)). Absent: no store, and a file an agent hands over is refused with "no artifact store configured". Present: `store` is required | — | now (S10) |
| `artifacts.store` | `fs` \| `s3`; required with the section. Names only what this build compiled in: `fs` needs the Cargo feature `artifacts-fs`, `s3` needs `artifacts-s3`, else exit 78 naming it. The section of the store chosen is required and the other one is an error | — | now |
