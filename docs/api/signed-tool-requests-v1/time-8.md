# Signed requests to a tool server (v1): Time: What the orchestrator does when it cannot sign

Part 8 of [Signed requests to a tool server (v1): Time](time.md).

## What the orchestrator does when it cannot sign

The relay sends **nothing** to a signed server it cannot sign for: the key does not parse, the owner or the path is longer than the
limits above, the clock is not readable, or the request has no thread (a signed server is called only for a thread, and the relay
always has one). The call fails as `Misconfigured` ("the server is not set up for use", [`thread-tools-v1.md`](../thread-tools-v1/attached-servers-and-the-relay-slice-8-14.md#errors-of-a-call)),
never as an unsigned request and never with a bearer. A server that answers 401 or 403 is `Unauthenticated` or `Forbidden`, as for any server;
the error and the steps hold no key, no header value and no claim.

## Worked example

A **throwaway** key, published here so that an implementation can check itself. **It is public: never pin it anywhere that matters,
and never sign anything with it outside a test.** The same values are in `orchestrator/crates/signed-request/tests/vectors/v1.json`,
and a test fails if this page and that file disagree.

Next: [part 9](time-9.md).
