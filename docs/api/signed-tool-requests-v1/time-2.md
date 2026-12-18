# Signed requests to a tool server (v1): Time: Replay

Part 2 of [Signed requests to a tool server (v1): Time](time.md).

## Replay

A signature is not single-use by itself, and `cratestack_cose::open_claims` remembers nothing. **The receiving side records the
`cti`.** After every other check has passed, it records `(kid, cti)` with the expiry `exp + 30 s` and refuses the request if the
pair was already there: an *atomic insert-if-absent*, so two replicas that see the same header at once let exactly one through.
A recorded `cti` can be forgotten once `exp + 30 s` has passed, because the same header fails the time check from then on.

The `cti` is recorded **last, and only for an object that passed everything else**, so a flood of garbage fills nothing. With
at most 60 seconds of life and one `cti` per HTTP request, the store holds the requests of about a minute (a tool server that
sees 100 requests a second holds some six thousand sixteen-byte entries).

## What a tool server must check

In this order, each before the next. **Any failure of 1 to 6 is the same answer**: `401`, with nothing that says which check
failed (the server's log may say). 7 is `403`.

Next: [part 3](time-3.md).
