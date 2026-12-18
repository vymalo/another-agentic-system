# Thread tools: what a person's server says

Part of [when a call to a person's server fails](own-servers-errors.md).

**What a server says is its own words, with the lent credential taken out.** A server may echo what it was sent: a tool returning the request's headers, or an error quoting the bad token. The exact value of each secret is replaced by `[redacted]` in these places:

- a result's content and structured part.
- a JSON-RPC error message.
- a listed tool's title, description and schemas.

This happens before the words reach the step (so the log, export and AG-UI stream), the agent and the operator's log line. Only the exact value is replaced, and only of 8 bytes or more. A server that encodes the credential first is not caught.

More: [the rmcp library](own-servers-logging.md).
