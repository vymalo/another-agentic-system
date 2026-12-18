# Renewal and failures

- **Single flight.** One caller decides and renews: a burst makes one login and one signing.
- **Renewal.** At `now >= not_after - renewalMargin`, with a new key each time.
- **A failed issue is remembered**, with or without a leaf. Nothing is asked of OpenBao for 30 s after `Unavailable` and 60 s after `Refused`. A refusal is a setup fault, but a fixed role is seen within a minute. Meanwhile a caller gets the old leaf if still valid, else the recorded error.
- **The pause cannot outlive its leaf.** It ends early when the held leaf lapses (the lapsed leaf and key are dropped). A pause longer from now than the pause itself (the wall clock stepped back) is not waited for. A renewal that fails is judged after the failure. The old leaf is served only if still valid then, otherwise `Unavailable`.
- Past `not_after`, a failed renewal is an error: there is no identity, and the provisioner sends nothing.

## Errors (`PlatformCredentialsError`, `Classify`)

| Cause | Error | Class |
|---|---|---|
| 400, 401, 403 from OpenBao | `Refused` | `Unauthenticated` (setup, not transient) |
| 5xx, network error, undocumented answer, missing token file, every leaf failing the check | `Unavailable` | `Transient` |
