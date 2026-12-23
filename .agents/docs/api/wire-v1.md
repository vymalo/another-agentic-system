# The wire (v1): inventory, JSON paths, phases and guardrails

For agents. The page for people is [the wire (v1)](../../../docs/api/wire-v1.md), with
[part 2](../../../docs/api/wire-v1/2-processes-and-limits.md). Read at `5207166d` on 2026-12-07. Nothing here is built
([ADR 0130](../../../docs/architecture/09-architecture-decisions.md)).

## Counts

One route pattern is one endpoint, whatever its methods; a procedure counts once.

| Servers of the orchestrator | Count | Status today |
|---|---|---|
| Procedures, `/rpc` (48) and `/public/rpc` (4) | 52 | JSON, CBOR and compact keys; the compact signed wire only through an edge |
| File routes (artifacts, shared artifacts, attachments, files, export) | 7 | bytes; standards-bound for the bytes, JSON answers |
| Probes, metrics, OAuth callback and metadata, API catalogue | 6 | standards-bound |
| Webhooks (`/webhooks/ci`, `/webhooks/github`) | 2 | standards-bound |
| `/mcp` for third-party MCP clients | 1 | standards-bound |
| Thread tools on the agents' listener | 1 | **JSON from first-party callers** |
| Credential broker, internal listener | 4 | **JSON from first-party callers** |
| **Total** | **73** | |

| Client calls of this repository | Count | Status today |
|---|---|---|
| Already compact: an agent on `wire: compact` | 1 | compact signed wire, inner CBOR |
| **JSON request bodies to a first-party server** | 5 | the chart's agents on `wire: a2a`, the utility model call, the provisioner, the broker run client, the web's procedure calls |
| Standards-bound or third-party | 12 | card fetch, registry, a file an agent points at, OIDC token, dac-plane, OAuth for people's MCP servers, MCP tool servers, OpenBao secrets, OpenBao PKI, JWKS, object storage, the web's sign-in calls |
| **Total** | **18** | the `wire: a2a` client counts once, under JSON: it also serves third-party agents, which keep it |

## Inventory: servers

| Endpoint | Where | Encoding today |
|---|---|---|
| `/rpc/procedure.<name>` | `orchestrator/crates/api/src/lib.rs:781` (`orch_rpc::chat_router`), `orchestrator/crates/rpc/src/registry.rs` | CrateStack: JSON, CBOR, compact keys; `@stream` answers `application/cbor-seq`; forwards in process to a handler as `application/json` (not a network hop) |
| `/public/rpc/procedure.<name>` | `orchestrator/crates/api/src/lib.rs:736` | the same, outside the identity layer |
| Files (procedures since ADR 0133) | `orchestrator/crates/rpc/src/registry.rs` (`file`, `upload` rows), `orchestrator/crates/api/src/files.rs`, `attachments.rs`, `artifacts.rs` | `Bytes` in a CBOR call, a stream of `FileFrame` (head, pieces, or a redirect) out; no plain file route is served |
| Probes and metrics | `orchestrator/crates/api/src/lib.rs:407-409` | text |
| OAuth callback and client metadata | `orchestrator/crates/api/src/lib.rs:746`, `:764` | standard |
| API catalogue | `orchestrator/crates/api/src/catalog.rs:511` | `application/linkset+json` |
| Webhooks | `orchestrator/crates/surface-webhook/src/generic.rs:100`, `github.rs:122` | JSON, HMAC |
| `/mcp` | `orchestrator/crates/surface-mcp/src/lib.rs:322` | MCP Streamable HTTP |
| Thread tools | `orchestrator/crates/surface-thread-tools/src/lib.rs:223`, route `guard.rs:23`; signature check `orchestrator/crates/agent-verify` (`Request-Signature` over the body's hash) | MCP JSON-RPC, JSON |
| Credential broker | `orchestrator/crates/credential-broker/src/routes.rs:201-204` | JSON |

## Inventory: client calls

| Call | Where | Encoding today | First-party server? |
|---|---|---|---|
| Agent on `wire: compact` | `orchestrator/crates/agent-a2a/src/compact.rs`, `client.rs:408` | compact signed wire, inner `application/cbor`; data parts and file references carried in `message.parts` (`parts.rs`) | yes, compliant |
| Agent on `wire: a2a` | `orchestrator/crates/agent-a2a/src/client.rs:365` (JSON-RPC and REST transports, bearer) | A2A JSON, SSE | **yes for the chart's `coder` and `chat` (`deploy/chart/values.yaml:698`, `:707`) and `browser` (`deploy/chart/templates/_helpers.tpl:272`), and every agent of `dev/agents*.yaml`** |
| Agent card | `orchestrator/crates/agent-a2a/src/client.rs:338-344` | JSON discovery | standards-bound |
| A file an agent points at | `orchestrator/crates/agent-a2a/src/files.rs:154` | bytes | third-party |
| Utility model call | `orchestrator/crates/model-openai/src/lib.rs:356-382`; `orchestrator/crates/leaf/src/call.rs:55` | compact signed wire around **`application/json`**; JSON answer | **yes** |
| Agent registry | `orchestrator/crates/registry-platform/src/client.rs:446` | `GET`, linkset JSON | standards-bound |
| Platform API | `orchestrator/crates/provisioner-platform/src/lib.rs:484-492` | **JSON body**, JSON answer | **yes** |
| OIDC token for the provisioner | `orchestrator/crates/provisioner-platform/src/oidc.rs:119` | form | standards-bound |
| dac-plane | `orchestrator/crates/provisioner-dac-plane/src/lib.rs:224-330`, `discovery.rs:148-156`, `native.rs:73` | JSON | third-party |
| Broker run client | `orchestrator/crates/credential-broker/src/run_client.rs:128-140` | **JSON body** | **yes** |
| OAuth for a person's MCP server | `orchestrator/crates/credential-broker/src/http.rs:182-201` | form and JSON | third-party |
| MCP tool servers | `orchestrator/crates/tools-mcp/src/wire.rs:346`, `:458`, `:517` | MCP JSON, optionally `Tool-Request-Claims` | third-party |
| OpenBao | `orchestrator/crates/secrets-openbao/src/lib.rs:165`, `platform-credentials-openbao/src/pki.rs:235-259` | JSON | third-party |
| JWKS and discovery | `orchestrator/crates/auth-jwt/src/fetch.rs:82` | JSON | standards-bound |
| Object storage | `orchestrator/crates/artifacts-s3/src/lib.rs` | S3 | third-party |
| The web's procedure calls | `web/src/lib/api/rpc.ts:21`, `web/src/lib/api/stream-codec.ts:15` | **JSON body**, CBOR streams, JSON answers | **yes** |
| The web's sign-in and session calls | `web/src/lib/auth/sign-out.ts:25`, `config.ts:21`, `oidc.ts:16`, `web/src/lib/api/session-refresh.ts:114`, `web/src/lib/runtime-config.ts:67` | OIDC, a static file | standards-bound |

## Every JSON path between first-party components

1. The web to `/rpc` and `/public/rpc`: JSON bodies.
2. The orchestrator to its own agents on `wire: a2a`: A2A JSON-RPC with SSE answers.
3. The orchestrator to the model endpoint: a JSON body inside the signature, and a JSON answer.
4. The orchestrator to the Platform API: a JSON body and a JSON answer.
5. The orchestrator to the credential broker: a JSON body.
6. An adam agent to the thread tools: MCP JSON-RPC with a detached signature.
7. The platform's meter to the broker's account route: a JSON answer (a `GET`, no body).

The adam-rs and platform pages list the paths that start in those repositories.

## Phases

Each phase is one pull request per repository. A phase does not start before the one it depends on merges.

| Phase | This repository | Depends on | Guardrail |
|---|---|---|---|
| 1 | `tools/ci/json-paths.txt` lists the seven paths above; `tools/ci/no-json-requests.sh` fails on a JSON request type or encoder in a first-party client crate that the list does not name, and on a list that grew. Recording tests per client crate. | none | the script itself, shown failing on a planted `.json(` first |
| 2 | Parts on the compact wire (data parts, references, byte strings); the chart's `coder`, `chat` and `browser` move to `wire: compact`; `cargo xtask chart render-check` refuses `wire: a2a` for an agent the chart deploys | adam-rs phase 3 | the render check, and path 2 leaves the list |
| 3 | Thread tools over the compact signed wire, inner CBOR | adam-rs phase 5; the owner's answer on MCP | a listener test that refuses JSON on a signed call; path 6 leaves the list |
| 4 | The web's codec writes CBOR; `Accept` names CBOR | none | a Playwright route check that every `/rpc` request is CBOR; path 1 leaves the list |
| 5 | The broker's routes take and answer CBOR; the run client, the provisioner (signed, `Accept: application/cbor`) and the utility model call (inner CBOR) leave JSON | platform phase 2; the model endpoint's CBOR | paths 3, 4, 5 and 7 leave the list |
| 6 | Refusals follow `Accept`; file keys and a presign procedure; an in-process verifier for `/rpc`; SSE with JSON items for third-party streams | none | `tests/contract.rs`: every procedure answers CBOR and JSON with the same value |
| 7 | `415 compact_required` for a JSON body on a first-party credential | an empty list | a test per credential kind; a third-party bearer still gets JSON |

## Questions for the owner

1. The thread tools: CBOR inside the signature, which departs from MCP's UTF-8 rule, or UTF-8 JSON inside it? The
   design recommends CBOR.
2. The web in a browser: plain CBOR with DPoP until the web holds a device key? The design recommends yes.
3. Refusals in CBOR for first-party clients, which amends ADR 0102 decision 6? The design recommends yes.
4. Discovery documents stay JSON for every client? The design recommends yes.
