# orch-api

The HTTP edge of the orchestrator: an axum 0.8 router whose identity layer asks the `Authenticator` port,
RFC 9457 problems, the resource API (agents, thread list and details, export, cancel)
and health, over `orch_app::App`. Interaction surfaces plug into it, and
`health_router` serves health alone.

## Where it sits

The always-mounted part of the HTTP interface between the chat UI and the
orchestrator. It depends on [`orch-app`](../app/README.md),
[`orch-ports`](../ports/README.md) (generic over `Ports`) and
[`orch-core`](../core/README.md); it names no adapter and no surface. The
interaction routes live in surface crates that depend on this one
([`orch-surface-agui`](../surface-agui/README.md)); the
binary ([`orchestrator`](../../bin/orchestrator/README.md)) mounts the ones
`ORCH_SURFACES` names
([ADR 0012](../../../docs/architecture/09-architecture-decisions.md)).

## The person's prompt at intake

`check_prompt_signature` is the one check of a person's envelope for every route that writes their words: the AG-UI run
(in `orch-surface-agui`), `startChildSession`, `forkThread` and the MCP `answer`. It recomputes `p` and the binding from the
request as it arrived and returns the envelope **with its binding**, or nothing: a listed client's prompt without a valid
envelope is a `403`, any other client's envelope that is not the request's is dropped, and a binding over 1 KiB is a
`400`. `forkThread` reads the envelope from the `Prompt-User-Signature` header only. `tests/fork_signature.rs` holds it.

## The public API catalogue

`catalog` (`Catalog`, `CatalogSpec`, `ApiSpec`, `LinkSpec`, `CatalogError`) serves `GET` and `HEAD /.well-known/api-catalog` ([ADR 0117](../../../docs/architecture/09-architecture-decisions.md),
[the contract](../../../docs/api/api-catalog.md)). The binary builds a `Catalog` from the `catalog` section of the file, and
`ApiConfig::catalog` mounts it beside the identity layer, never under it. `Catalog::new` runs the rules (no operator path, no
credentials, no fragment, no query on an anchor) and names the key, never the value. `None` mounts no route.

## The agents' listener

`agent_router(surfaces)` builds the router of the agents' own port (`server.agentListener`,
[ADR 0122](../../../docs/architecture/09-architecture-decisions.md)). It serves the machine routes of the surfaces and
nothing else, at the root. It has the body limit, tracing and request ids of every served router. It has no identity layer, so a
stamp or an identity header sent there is never read; each surface's own guard is the only check. Every other path
is the `404` problem. `tests/agent_router.rs` holds it.

`GET /api/me/usage` answers the month split by client kind (`clients`). `/metrics` adds `threads_created_total{client}` and
`user_messages_total{client}`. Once the identity layer accepts a request, its span records `client_kind`. Each says the kind
the edge stamped or `unknown`, never the device ([ADR 0119](../../../docs/architecture/09-architecture-decisions.md)).
`tests/usage.rs` holds the split.

## Features and environment

No Cargo features. The crate reads no environment variables; `AUTH_DEV_USER` is
read by the binary and passed in as `AuthConfig`.

## See also

[`orch-app`](../app/README.md), [`orch-e2e`](../e2e/README.md), and the
web client in [`web/`](../../../web/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests
