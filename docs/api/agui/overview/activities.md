# Activities and gates

Each is a projection of the log; the linked page has the frames.

| Feature | What a client sees | Page |
|---|---|---|
| **Verification gate** ([ADR 0018](../../../architecture/09-architecture-decisions.md)) | a run stays open while the work is verified: `vymalo.check` and `vymalo.rework` activities, `job` in the `STATE_SNAPSHOT`, `RUN_ERROR` `checks_failed`. A run asks for it in `forwardedProps["vymalo.gate"]` | [verification](../verification-the-gate/verification-the-gate.md#verification-the-gate) |
| **Verifier agent** | a subagent of its own; the web renders it | [the verifier](../the-agent-s-checks-artifact/the-agents-checks-artifact-3.md#the-verifier-as-a-subagent) |
| **CI reports** ([ADR 0017](../../../architecture/09-architecture-decisions.md)) | a `vymalo.ci` activity per report | [CI results](../verification-the-gate/ci-results-vymaloci.md#ci-results-vymaloci) |
| **UI catalog** ([ADR 0023](../../../architecture/09-architecture-decisions.md)) | `forwardedProps["vymalo.uiCatalog"]` on a run, the `ui_catalog` event, `thread.uiCatalog` in the snapshot | [the UI catalog](../locale/commands-3.md#the-ui-catalog) |
