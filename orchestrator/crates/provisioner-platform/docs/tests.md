# Tests

**`tests/platform.rs`** runs `orch_ports::agent_provisioner_conformance!` against an in-process stand-in of the owner routes, written from the OpenAPI document (bearer, `ETag`, `If-None-Match: *`, `If-Match`, `404` for another owner). It is a stateful axum server, not a WireMock stub, because cases make an agent and read it back. It also checks:

- a wrong token makes nothing; another owner's same-named agent is never written;
- the form sent (account beside `name`, `owner`, `suspend`, on create, suspend and resume); a configured form with an `account` is refused at build;
- the account is in no error (`Display`, `Debug`, cause chain) even when the stand-in quotes the request back;
- a wait that times out; an unreachable platform;
- states: `Blocked` for a store not ready is waited for; `NameConflict` and `CNPGNotInstalled` are refused at once; look-alike conditions and `ConfigInvalid` are waited for (`NotReady { last: Blocked }`); `Degraded` is waited for, and stays `NotReady { last: Degraded }`.

More: [cloud agents, mTLS](tests-more.md).
