# Typed artifacts

Every `vymalo.*` activity (`status`, `artifact`, `error`, `action`, `check`, `ci`, `rework`, `job`, `step`) carries `at`, its log event's time (RFC 3339); `a2ui-surface`, not ours, has none.

The projection reads each artifact as the core's gate does (`orch_core::recognise_artifact`) and says what it is. `name`, `mimeType`, `uri`, `text` are kept as sent. Added fields:

| `kind` | When | Fields added |
|---|---|---|
| `branch` | `branch {repository, branch, commit}` that the gate accepts | `repository` (`host/owner/name`, lower case), `branch`, `sha`, `shortSha` (7) |
| `checks` | `checks {passed, commit, summary?, findings?, base_commit?}` that the gate accepts ([the artifact](../gate/checks-artifact.md)) | `passed`, `sha`, `shortSha`; findings stay in `text` and the `vymalo.check` card |
| `pull_request` | `pull_request` (data part `url`, `number?`, `repository?`, `branch?`) or "Pull request" (url part): an `https` URL of at most 2 KiB on one line, no backslash, no user information (`@`) | `url`, and `number?` and `repository?` **read from the URL** (the digits after `/pull/`, `/pulls/` or `/merge_requests/`, and the `host/owner/name` before it; both absent when the URL is not of that shape). A disagreeing payload `repository` or `number` is ignored, so a card cannot label a link falsely. `branch?` is the payload's |
| `files_changed` | `files_changed {files: [{path, status?, added?, removed?, from?}], more?}` ([the artifact](../../steps-v1/artifacts.md)): at least one entry with a usable `path` | `files` (at most 200, in the agent's order; each `path`, and `status?` of `added`, `modified`, `deleted` or `renamed`, `added?` and `removed?` line counts, `from?` for a rename), and `more?`, the files left out |
| `sources` | `sources {messageId, sources: [{url, title?, snippet?}]}` ([the artifact](../../steps-v1/artifacts.md)): a `messageId` of at most 128 bytes and at least one `https` link | `messageId`, the agent's id of the answer the sources are for, and `sources` (at most 20; each `url`, `title?` cut at 300 bytes, `snippet?` cut at 500). `title`, `snippet` and every `path` are **untrusted** text |
| `file` | Anything else: a `branch` or `checks` artifact the gate cannot use, a pull request without a usable URL, a `files_changed` or `sources` artifact with nothing usable in it, a file that was **not** kept (no `href`; an `error` says why) | nothing |

Kept files: [files](typed-artifacts-files.md).
