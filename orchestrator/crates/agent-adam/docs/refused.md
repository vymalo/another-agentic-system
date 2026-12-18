# Refused sends

Fail closed: nothing is sent.

| Send | Why |
|---|---|
| A message with files (`SendRequest.attachments`, [`attachments.md`](../../../../docs/api/attachments.md)) | `Unsupported`, no link is asked for. The pinned adam-rs does not fetch a URL part; it writes `[linked: <url>]` into the text, cut at 512 characters (read from source at `9f90f1e`, not run). The model would read a signed link and the journal would keep it. Case `attachments_are_carried_or_refused_never_dropped` |
| `SendRequest.data` or `files` (ADR 0128) | `Unsupported`; case `parts_are_carried_or_refused_never_dropped` |
| Child-session start or close (`SessionStart`, `SessionClose`, `child-sessions/v1`, ADR 0072) | the card lists no extension |
| `SendRequest.tier` (ADR 0061) | the card lists no tier, so a tier would be dropped |
| `SendRequest.steer` (`steer/v1`, ADR 0036) | the only kind, `echo`, ends in one step; the dispatcher delivers the message after the turn |
| A selected release, an A2UI action | `Rejected` |
