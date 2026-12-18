# Signed requests: when the orchestrator cannot sign

Part of [keys and rotation](keys.md).

The relay sends nothing to a signed server it cannot sign for. That happens when:

- the key does not parse, or the owner or the path exceeds the limits.
- the clock is unreadable.
- the request has no thread (a signed server is called only for a thread, which the relay always has).

The call fails as `Misconfigured` ("the server is not set up for use", [`thread-tools-v1.md`](../thread-tools-v1/relay-errors.md)), never as an unsigned request and never with a bearer. A server answering 401 or 403 is `Unauthenticated` or `Forbidden`, as for any server. The error and the steps hold no key, header value or claim.
