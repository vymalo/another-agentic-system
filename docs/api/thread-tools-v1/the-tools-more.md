# Thread tools: windows, team and secret tools

Part of [the tools](the-tools.md).

`request_upload` is described in [uploads](../uploads-v1/request-upload.md). Each other tool here is `main` only (an asked agent is offered none, and a call by name is `not_main_caller` before arguments are read), and a refusal is a tool error whose text starts with a code.

| Tool | Does | Provider and contract |
|---|---|---|
| `request_upload` | A presigned `PUT` for a file too large for the message. `main` only, listed while uploads are offered and the card lists `uploads/v1` and `thread-tools/v1` | [`uploads-v1.md`](../uploads-v1/request-upload.md) |
| `window_open`, `window_look`, `window_act`, `window_close` | A view onto a page the run produces. Built 2026-11-28 on the fake adapter only. Codes: `not_main_caller`, `window_unknown`, `url_refused`, `too_many_windows`, `invalid`, `unavailable` | `WindowTools`, only with the Cargo feature `window-fake`: [`windows-v1.md`](../windows-v1.md), [ADR 0092](../../architecture/09-architecture-decisions.md) |

More: [team tools](the-tools-team.md).
