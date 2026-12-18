# Typed artifacts

Every `vymalo.*` activity (`status`, `artifact`, `error`, `action`, `check`, `ci`, `rework`, `job`, `step`) carries `at`, its log event's time (RFC 3339); `a2ui-surface`, not ours, has none.

The projection reads each artifact as the core's gate does (`orch_core::recognise_artifact`) and says what it is. `name`, `mimeType`, `uri`, `text` are kept as sent. Added fields:

| `kind` | When | Fields added |
|---|---|---|
| `branch` | `branch {repository, branch, commit}` that the gate accepts | `repository` (`host/owner/name`, lower case), `branch`, `sha`, `shortSha` (7) |
| `checks` | `checks {passed, commit, summary?, findings?, base_commit?}` that the gate accepts ([the artifact](../gate/checks-artifact.md)) | `passed`, `sha`, `shortSha`; findings stay in `text` and the `vymalo.check` card |
| `pull_request` | `pull_request` (data part `url`, `number?`, `repository?`, `branch?`) or "Pull request" (url part): an `https` URL of at most 2 KiB on one line, no backslash, no user information (`@`) | `url`, and `number?` and `repository?` **read from the URL** (the digits after `/pull/`, `/pulls/` or `/merge_requests/`, and the `host/owner/name` before it; both absent when the URL is not of that shape). A disagreeing payload `repository` or `number` is ignored, so a card cannot label a link falsely. `branch?` is the payload's |
| `file` | Anything else: a `branch` or `checks` artifact the gate cannot use, a pull request without a usable URL, a file that was **not** kept (no `href`; an `error` says why) | nothing |

Kept files: [files](typed-artifacts-files.md).
