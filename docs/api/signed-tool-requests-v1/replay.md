# Signed requests: replay

Part of [signed requests to a tool server (v1)](../signed-tool-requests-v1.md).

A signature is not single-use, and `cratestack_cose::open_claims` remembers nothing. **The receiving side records the `cti`.** After every other check passes, it records `(kid, cti)` with expiry `exp + 30 s` and refuses the request if the pair was already there. The insert is atomic (insert-if-absent), so two replicas seeing the same header at once let exactly one through. A recorded `cti` can be forgotten after `exp + 30 s`, since the same header then fails the time check.

The `cti` is recorded last, and only for an object that passed everything else, so a flood of garbage fills nothing. An object lives at most 60 seconds and each request has one `cti`, so the store holds about a minute of requests. At 100 requests a second that is some six thousand sixteen-byte entries.

An object lives from signing until `exp + skew`: it is accepted once, then any presentation is `401` (replayed or expired). The relay never sends an object twice, and signing a request fails before anything is sent.
