# Intake and listeners

## The person's prompt

`check_prompt_signature` is the one check of a person's envelope for every route that writes their words: the AG-UI run, `startChildSession`, `forkThread` and the MCP `answer`. It recomputes `p` and the binding from the request as it arrived and returns the envelope with its binding, or nothing:

- a listed client's prompt without a valid envelope: `403`;
- any other client's envelope that is not the request's: dropped;
- a binding over 1 KiB: `400`.

`forkThread` reads the envelope only from the `Prompt-User-Signature` header. Test: `tests/fork_signature.rs`.

## The API catalogue

`catalog` (`Catalog`, `CatalogSpec`, `ApiSpec`, `LinkSpec`, `CatalogError`) serves `GET` and `HEAD /.well-known/api-catalog` ([ADR 0117](../../../../docs/architecture/09-architecture-decisions.md), [contract](../../../../docs/api/api-catalog.md)). The binary builds it from the `catalog` section; `ApiConfig::catalog` mounts it beside the identity layer, never under it. `Catalog::new` refuses an operator path, credentials, a fragment, and a query on an anchor, naming the key, never the value. `None` mounts no route.

See also [parts and the agents' listener](listener.md).
