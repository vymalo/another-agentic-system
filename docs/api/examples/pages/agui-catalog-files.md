# AG-UI streams: CI, catalog and files

Part of [AG-UI streams](ag-ui-streams.md).

- **`catalog`, `run-catalog`, `connect-catalog`** are the UI catalog ([`agui.md`](../../agui/locale/commands-3.md#the-ui-catalog), ADR 0023). `ui_catalog` has no frame, so each run is ordinary, and the trace is `thread.uiCatalog` (`{catalogId, version, digest}`) in every `STATE_SNAPSHOT`. Version 1 in job 1, version 2 from job 2, still 2 in job 3 (version 1 was already known).
- **`file`** is a stored file ([`agui.md`](../../agui/reasoning/reasoning-6.md#typed-artifacts), ADR 0032): one `vymalo.artifact` activity (`evt-3`, in the agent's invocation) with none of the bytes. Its members are `kind: "file"`, `href` (`/api/threads/<thread-id>/artifacts/<sha256>`), `sha256`, `size`, `filename` and `preview: "image"`.
- **`ci`** is the CI gate (ADR 0017, [`agui.md`](../../agui/verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci)). It is one run across two attempts:
  - the `vymalo.check` card of source `ci` (`check-1-1-ci`, pending then failed).
  - the `vymalo.ci` card between (`ci-<sha>-ci/build`, `replace: true`) with conclusion, `passed`, `shortSha`, url and summary.
  - `vymalo.rework` and the next subagent, then the same again for the green report.
