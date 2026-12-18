# Thread tools: an ask is never sent without the grant

Part of [the message](the-message.md).

**An ask is never sent without the grant** ([ADR 0026](../../architecture/09-architecture-decisions.md)). A message naming an asked agent (`caller = ask:<n>`), to a card listing the extension, is sent with the grant or not at all. If no token can be minted (a mint error, or a worker started without `threadTools` while the control plane serves the endpoint), the adapter answers `NotSent` and the ask fails at once with `ask_finished.error` "the ask was not sent: no thread-tools token could be minted (no issuer is configured)". No task starts and the job goes on. The asked agent reads `caller` from the token to know an agent asked it (adam-coder asks no consent then): without it, it would take the ask for a person's.

Tested: a card without the exact URI, an adapter with no keys, or a request with no grant gets exactly the old message. The token is searched for everywhere: every log line of a send at the most verbose level, and in end-to-end the log, thread, export, every AG-UI frame and every row of every table on Postgres.
