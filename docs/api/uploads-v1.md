# A2A extension: uploads (v1)

- **URI:** `https://agents.vymalo.com/a2a/extensions/uploads/v1`.
- **Status:** ⚠️ partial · The orchestrator's side is built and proven on mocks and a local RustFS. Not built: the rollout, the web's upload surface (owner: backend only), the orphan sweep (open question 46). The adam-rs client side has a scenario, `cargo xtask ci upload-e2e`, not yet run in CI. It needs the S3 store with a public files host ([ADR 0032](../architecture/09-architecture-decisions.md)).
- **Decided in:** [ADR 0058](../architecture/09-architecture-decisions.md), [ADR 0008](../architecture/09-architecture-decisions.md). See [`extensions.md`](extensions.md).
- **Defined by** the orchestrator. **Used by** agents that make files larger than a message carries (`raw`, base64, at most `artifacts.maxFileBytes`, 10 MiB).

The agent asks the orchestrator for one presigned `PUT`, sends the bytes straight to the bucket and hands back a reference. It never holds a store credential and the orchestrator never receives the bytes.

![A large file goes to the bucket, then is named](uploads-v1/flow.svg)

![The states of an upload slot](uploads-v1/lifecycle.svg)

[Who does what](uploads-v1/who-does-what.md), [card](uploads-v1/card-activation.md), [`request_upload`](uploads-v1/request-upload.md), [errors and built behaviour](uploads-v1/request-upload-errors.md), [artifact](uploads-v1/artifact.md), [deletion](uploads-v1/deletion.md), [limits](uploads-v1/limits.md), [security](uploads-v1/security.md), [files host](uploads-v1/files-host.md), [downloads](uploads-v1/downloads.md), [download answer](uploads-v1/download-answer.md), [conformance](uploads-v1/conformance.md), [what is left](uploads-v1/left.md), [known gaps](uploads-v1/gaps.md), [verified](uploads-v1/verified.md).
