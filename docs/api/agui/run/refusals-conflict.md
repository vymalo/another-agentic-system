# Run refusals: 409

- `code: stop_pending`: a stop holds a message and it or this one is signed ([signed messages](send-signed.md)).
- With `vymalo.fork`: the turn to copy is still going on (`code: turn_open`), or the thread exists and is not the fork this request made.
- The thread targets another agent.
- A run is open and the run is not a message with `vymalo.send` (`detail` says what would be served).
- The run carries an A2UI action and the thread is finished (`done`, `failed`, `cancelled`). A **message** on a finished thread is served and starts the next job; a stop has nothing to stop there (422).
- The run continues a thread and asks for a `vymalo.gate` different from the thread's. The gate is fixed at creation, also for the loser of a race to create it.
