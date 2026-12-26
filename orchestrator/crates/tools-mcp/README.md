# orch-tools-mcp

`ToolServerClient` over MCP: the orchestrator as a **client** of an MCP server, to list its tools and
call one. It is `rmcp`'s client over streamable HTTP behind the port in
[`orch-ports`](../ports/README.md), so the relay of the thread-tools endpoint
([`thread-tools/v1`](../../../docs/api/thread-tools-v1.md), [ADR 0024](../../../docs/architecture/09-architecture-decisions.md))
sees the port's types and never an MCP library type.

## Where it sits

An **adapter** of the `ToolServerClient` port
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)): the one
implementation that speaks the network. The in-memory one, `MemoryToolServers`, is in `orch-ports`
(feature `testkit`). Its one user is the relay
(`RelayTools` of `orch-surface-thread-tools`): the binary composes this client into it behind its feature `tool-relay`
(default). The client side of `rmcp` is enabled in this crate's manifest only (the
workspace entry has the server side, which the surfaces use). The server a person lists is the
deployment's own (`toolServers` of the configuration, [`config.md`](../../../docs/api/config/tools/tool-servers.md)),
never one a person or an agent typed.

## The person's stamp

An endpoint `with_person_stamp` is sent the headers of [the stamp](../../../docs/api/thread-tools-v1/person-stamp.md) (`src/stamp.rs`) and no credential. `tests/stamp.rs` holds what every request carries and what is never sent.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

## The documents of a project

`HttpProjectDocuments` erases a deleted project's documents: `DELETE <eraseUrl>/<project id>`, as the orchestrator (`src/project_documents.rs`). Only a 204 counts as done. `tests/project_documents.rs` holds the request and what counts as a failure.
