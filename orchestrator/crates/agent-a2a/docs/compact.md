# The compact signed wire (`wire: compact`, ADR 0126)

An endpoint is on one of two wires (`AgentTransport::A2a { wire }`). `wire: a2a` is standard A2A with an optional bearer, for an agent that is not ours. `wire: compact` is the default, for our own agents.

`CompactTransport` (`src/compact.rs`) is an `a2a_client::Transport` over the generated client of adam-rs's `a2a.cstack`. Each A2A method is the procedure of the same name on `POST <agent>/rpc/procedure.<name>`. The orchestrator's own leaf signs the call (`A2aConfig::signing`, [`orch-leaf`](../../leaf/README.md)). The stream mapper, extensions and error classes are the standard wire's.

- Every input carries `caller` (`sub`, `device`, `kind` of the edge's stamp), `thread` and `iat` (now).
- The person's signed prompt is the `envelope` (`user` and `binding`, byte for byte), so the `prompt-statement/v1` metadata is not written.
- The assertion of `identity/v1` goes on this wire too: the stamp says who asks, and neither their linked account nor the project.
- The extensions a call activates are the input's `extensions`. No bearer is sent.
- The call comes from `SendRequest::person` and `TaskHandle::person` (`PersonStamp`). A call with no person or no leaf is `AgentError::NotSent` and nothing reaches the agent. The agent card is still read with a plain `GET`.

Test: `tests/compact_wire.rs` runs an agent that checks the signature with `adam_cose_stream` under the leaf's key and reads the stamp.
