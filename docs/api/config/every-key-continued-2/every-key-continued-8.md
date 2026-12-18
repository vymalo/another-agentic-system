# The orchestrator's configuration file: Every key (continued) (8 of 16)

[All parts](../every-key-continued-2.md)

| Key | Type, default | Replaces | When |
|---|---|---|---|
| `artifacts.s3.presignTtlSecs` | 30 to 3600, `300`. How long the URL of a redirected download works; the two link routes (`/api/shared`, `/api/public/shared`) use at most 60 seconds of it, so a revoked link stops serving within a minute. Used by `downloads: redirect`, and range-checked whatever `downloads` is (a value out of range is refused even when files are streamed) | — | now (6b, 2026-10-14) |
| `artifacts.maxFileBytes` | 1 to 268435456 (256 MiB), `10485760` (10 MiB). Read by the ingest (ADR 0032, S11): a larger file is not kept; the agent's artifact is logged without it, with an error "the file is too large to keep" | — | now |
| `artifacts.maxPerJobBytes` | 1 to 4294967296 (4 GiB), `104857600` (100 MiB). The bytes of files one job (one run of an agent) keeps; a job also keeps at most 50 files (not a key). A file over either is refused like one over `maxFileBytes` | — | now (S11) |
