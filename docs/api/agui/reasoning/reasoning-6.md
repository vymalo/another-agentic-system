# AG-UI binding: Reasoning (6 of 10)

[All parts](../reasoning.md)

- **The web** ([`web/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/web/README.md#thinking)) reads the live frames as drafts and the log's as the runtime's reasoning part, and draws one closed "Thinking" block above the turn's words.

### When: `at`

Every `vymalo.*` activity (`status`, `artifact`, `error`, `action`, `check`, `ci`, `rework`, `job`, `step`)
carries `at`, the time of its log event (RFC 3339, as `Event.at`), so a client can show when a step
happened without the log. `a2ui-surface` is not ours and has none.

### Typed artifacts

The projection reads each artifact the way the core's gate does (`orch_core::recognise_artifact`)
and says what it is, so a client renders a card without parsing agent output:

| `kind` | When | Fields added |
|---|---|---|
| `branch` | `branch {repository, branch, commit}` that the gate accepts | `repository` (`host/owner/name`, lower case), `branch`, `sha` (full), `shortSha` (7) |
| `checks` | `checks {passed, commit, summary?, findings?, base_commit?}` that the gate accepts (a finding is a string or an object `{check?, message?, preexisting?, base_commit?}`, see [The agent's `checks` artifact](../the-agent-s-checks-artifact/verification-the-gate-continued.md#the-agents-checks-artifact)) | `passed`, `sha`, `shortSha`. The findings stay in `text` and in the `vymalo.check` card |
