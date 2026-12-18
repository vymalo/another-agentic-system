# The agents' listener

`server.agentListener` binds a second port that serves the thread tools and nothing else ([ADR 0122](../../../../docs/architecture/09-architecture-decisions.md), [reference](../../../../docs/api/config/the-internal-listener-the-run-routes.md#the-agents-listener)). `server.listen` stops serving them: on the agents' port they answer, on the API's port they are a `404`.

- Only a process that serves routes binds it; it drains with the control plane.
- The log line `the agents' listener serves the thread tools` carries its `addr`. Test: `tests/agent_listener.rs`.
- A file in an edge mode with the thread tools and no such listener exits 78. So does a file with `auth.edge`.

## TLS

With `server.agentListener.tls` (`certFile`, `keyFile`) the port speaks TLS.

- `src/tls.rs` reads the PEM files before binding. A file it cannot use exits 78 and names the key.
- Each handshake runs in its own task with a 10-second limit. It offers `http/1.1` and asks for no client certificate.
- The start line carries `tls=true`.
- Tests build a CA and a leaf with `rcgen` and call the listener with `reqwest`.
