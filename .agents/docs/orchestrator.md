# The orchestrator: for agents

The page for people: [How the orchestrator works](../../docs/orchestrator.md).

## Crate layout

**Built.** The workspace (`orchestrator/Cargo.toml`, `members = ["crates/*", "bin/*"]`) has fifty-two
library crates (two of them test-only, and one a signer for tests) and one binary. Dependencies below are read from the `Cargo.toml` files. Each crate has
a README with its API, environment and tests; the [workspace README](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/README.md#crates)
has the same map with one line per crate.

```mermaid
flowchart TB
  accTitle: Flow: crate layout
  subgraph G_CORE["Core: pure, no async, no I/O"]
    core["<b>orch-core</b><br/>ThreadState, Event, Input, Command,<br/>transition(), error classes"]
  end
  subgraph G_PORTS["Ports: traits only"]
    ports["<b>orch-ports</b><br/>ThreadStore (threads, events, outbox, inbox, watches), UsageLedger (what each person used, ADR 0065), ThreadSearch (the index of the words of a person's threads, ADR 0068), PromptStore (a person's prompt library, ADR 0070), Wakeup,<br/>AgentClient, AgentRegistry, EntitlementSource (a person's plan, read on a sweep, fails closed), ChatModel, ArtifactStore, ToolServerClient, Authenticator, Clock, IdGen, Ports<br/>UserToolServerStore, SecretStore, CredentialBroker (port), egress guard, UserToolPorts (definitions + broker + pending authorizations, no secret store; the mode is the constructor's) + PendingAuthorizations (OAuth state to owner and server, hashed, taken once) + the refusing NoUserToolServers / NoSecrets / NoBroker / NoPendingAuthorizations and the marker KeepsCredentials (ADR 0046)<br/>feature testkit: memory impls + conformance"]
  end
  subgraph G_ADAPT["Adapters: implement the ports"]
    pg["<b>orch-store-postgres</b><br/>ThreadStore + Wakeup + UsageLedger (the people's usage, written in the append transaction) + ThreadSearch (the keys of titles and messages, written in the same transaction) + UserToolServerStore (people's MCP server definitions) + PendingAuthorizations (OAuth state, hashed)<br/>tokio-postgres, LISTEN/NOTIFY, migrations"]
    a2a["<b>orch-agent-a2a</b><br/>AgentClient over A2A 1.0<br/>a2a-client-lf"]
    adam["<b>orch-agent-adam</b><br/>AgentClient over adam-rs agents in this process:<br/>server: the runtime on Postgres (binary feature agent-local, ADR 0015)<br/>embedded: an application's adam-engine on SQLite (ADR 0076)"]
    openai["<b>orch-model-openai</b><br/>ChatModel over OpenAI-compatible<br/>chat completions endpoints (titles, descriptions)"]
    toolsmcp["<b>orch-tools-mcp</b><br/>ToolServerClient over MCP (rmcp client, streamable HTTP)<br/>list a server's tools, call one; credentials never printed"]
    broker["<b>orch-credential-broker</b><br/>CredentialBroker over SecretStore + UserToolServerStore<br/>OAuth discovery, PKCE S256, resource, refresh, short leases; every fetch through the egress guard<br/>built by the binary when userToolServers.enabled and secrets is set; used by the authorize route and the OAuth callback (ADR 0046, slice 4c)"]
    secretspg["<b>orch-secrets-pg</b><br/>SecretStore in the orchestrator's own Postgres<br/>AES-256-GCM, key by id, rewrap (feature secrets-pg; used by `secrets rewrap` and, when userToolServers.enabled, by the service, ADR 0046)"]
    artfs["<b>orch-artifacts-fs</b><br/>ArtifactStore over a directory<br/>atomic rename, mode 0600 (feature artifacts-fs)"]
    arts3["<b>orch-artifacts-s3</b><br/>ArtifactStore over an S3 bucket<br/>object_store, aws only (feature artifacts-s3)"]
    authjwt["<b>orch-auth-jwt</b><br/>Authenticator over bearer tokens (JWT) and the issuer's JWKS<br/>fails closed (feature auth-jwt)"]
    authheader["<b>orch-auth-header</b><br/>Authenticator over X-Auth-Request-Email<br/>(feature auth-header)"]
    authedge["<b>orch-auth-edge</b><br/>Authenticator over the edge's stamp,<br/>from the edge's peers only (feature auth-edge)"]
    registry["<b>orch-registry-platform</b><br/>AgentRegistry over the platform's agent-registry/v1<br/>read live, cache headers, fails closed (feature registry-platform)"]
  end
  subgraph G_MAP["Pure helpers of the adapters and a surface: no async, no I/O"]
    a2amap["<b>orch-a2a-mapping</b><br/>A2A values to envelopes<br/>and idempotency keys"]
    token["<b>orch-thread-token</b><br/>the thread-tools token: HS256 JWS,<br/>claims, keys, issuer, vectors"]
    statement["<b>orch-prompt-envelope</b><br/>the person's prompt envelope: p recomputed from the request,<br/>iat window, the binding; no cryptography (ADR 0087)"]
    signed["<b>orch-signed-request</b><br/>the signed requests to a tool server: a COSE_Sign1 claim object,<br/>Ed25519, bound to the request, its thread and its owner (ADR 0080)"]
    leaf["<b>orch-leaf</b><br/>the orchestrator's own signing leaf (ADR 0126): the holder that renews it, readiness,<br/>and one call signed on the compact signed wire; the key stays in memory"]
    config["<b>orch-config</b><br/>the configuration file: types, JSON Schema,<br/>three-pass validation, secrets by reference"]
    svgclean["<b>orch-svg-clean</b><br/>allow-list sanitizer for SVG<br/>quick-xml, served inline"]
  end
  subgraph G_APP["Application: written against the ports"]
    app["<b>orch-app</b><br/>App: transition + commit loop, event_stream, thread_feed, receive<br/>authorization is enforced here on every read and act (the model moved to orch-authz)<br/>Dispatcher: durable outbox worker, live relay<br/>InboxWorker: timers and stored reports<br/>implements the traits of orch-workers, UserToolHost and ScheduleHost"]
    workers["<b>orch-workers</b><br/>schedule worker, thread and usage sweeps, file purge<br/>loops and timing over narrow traits that App implements"]
    usertools["<b>orch-user-tools</b><br/>people's own MCP servers: add, edit, delete, OAuth authorization<br/>logic over the UserToolHost trait that App implements"]
    schedules["<b>orch-schedules</b><br/>a person's schedules: make, list, get, delete, the ones an agent keeps<br/>logic over the ScheduleHost trait that App implements"]
    authz["<b>orch-authz</b><br/>roles to permissions, always over the person's own threads (ADR 0039)<br/>Policy, Access, Requester; pure, no I/O"]
  end
  subgraph G_EDGE["HTTP edge"]
    agentverify["<b>orch-agent-verify</b><br/>the check of an agent's Request-Signature on the agents' listener (ADR 0126): a layer, kind agent only"]
    api["<b>orch-api</b><br/>identity, RFC 9457 problems, the handlers of the<br/>resource API, health, SurfaceRoutes; mounts /rpc"]
    rpc["<b>orch-rpc</b><br/>the chat API as CrateStack RPC (ADR 0125):<br/>/rpc and /public/rpc, each procedure forwards in<br/>process to a handler; the four AG-UI streams stream"]
  end
  subgraph G_SURF["Interaction surfaces: mounted by ORCH_SURFACES"]
    surfagui["<b>orch-surface-agui</b><br/>handlers of runAgent, connectThread,<br/>getAgentCapabilities, history;<br/>served as procedures by orch-rpc"]
    surfwh["<b>orch-surface-webhook</b><br/>POST /webhooks/ci, /webhooks/github<br/>machine routes, HMAC guard"]
    surfmcp["<b>orch-surface-mcp</b><br/>/mcp, streamable HTTP, stateless<br/>machine route, bearer tokens"]
    surftt["<b>orch-surface-thread-tools</b><br/>/thread-tools/{id}/mcp, streamable HTTP, stateless<br/>machine route, HMAC token, get_ui_catalog, turn_output,<br/>ask_agent (AskTools), the relay of attached MCP servers' tools,<br/>the thread owner's own among them (ADR 0046)"]
  end
  subgraph G_AGUI["AG-UI: pure, no async, no I/O"]
    proto["<b>orch-agui-proto</b><br/>AG-UI 1.0 wire types, vendored schema,<br/>feature testkit"]
    proj["<b>orch-agui-projection</b><br/>Projector: events to frames<br/>translate: RunAgentInput to Input"]
  end
  subgraph G_BIN["Composition roots: one binary, one library"]
    bin["<b>orchestrator</b><br/>flags, env, AGENTS_FILE, wiring, shutdown<br/>features: surface-agui, surface-mcp, surface-thread-tools, tool-relay, surface-webhook, registry-platform, artifacts-fs, artifacts-s3, secrets-pg, auth-header, auth-jwt, auth-edge (default), agent-local (off)"]
    embed["<b>orch-embed</b><br/>Embedded: App + Dispatcher over orch-store-sqlite,<br/>the caller's AgentClient and static directory,<br/>no HTTP server (ADR 0076 decision 4)"]
  end
  subgraph G_EMBED["The embedded root's store: ADR 0076"]
    storesql["<b>orch-store-sqlite</b><br/>one SQLite file, WAL, one connection,<br/>one process, no Postgres"]
  end
  subgraph G_SDK["Client: generated from the schemas, publish = false"]
    sdk["<b>orch-sdk</b><br/>the Rust client of the chat API, generated by CrateStack<br/>from orchestrator/schema (ADR 0125); no hand-written call"]
  end
  subgraph G_TEST["Test support: publish = false"]
    ts["<b>orch-testsupport</b><br/>fake A2A agent, test instance, clients"]
    chatkit["<b>orch-chat-kit</b><br/>ChatHome conformance: replay, message id,<br/>402 limit event, 426 version gate"]
    e2e["<b>orch-e2e</b><br/>end-to-end tests, memory and Postgres"]
  end

  ports --> core
  pg --> ports
  a2a --> ports
  a2a --> a2amap
  a2a --> token
  adam --> ports
  registry --> ports
  toolsmcp --> ports
  toolsmcp --> signed
  openai --> leaf
  bin --> leaf
  broker --> ports
  secretspg --> ports
  artfs --> ports
  arts3 --> ports
  embed --> app
  embed --> storesql
  embed --> proj
  storesql --> ports
  authjwt --> ports
  authheader --> ports
  authedge --> ports
  adam --> a2amap
  a2amap --> ports
  app --> ports
  app --> authz
  app --> workers
  app --> usertools
  app --> schedules
  workers --> ports
  usertools --> ports
  schedules --> ports
  authz --> ports
  api --> app
  api --> rpc
  rpc --> ports
  rpc --> proto
  api --> ports
  api --> svgclean
  proj --> proto
  proj --> core
  bin --> app
  bin --> api
  bin --> pg
  bin --> config
  bin --> a2a
  bin -. "feature registry-platform" .-> registry
  bin -. "feature artifacts-fs" .-> artfs
  bin -. "feature artifacts-s3" .-> arts3
  bin -. "feature secrets-pg" .-> secretspg
  bin -. "feature auth-jwt" .-> authjwt
  bin -. "feature auth-header" .-> authheader
  bin -. "feature auth-edge" .-> authedge
  bin -. "feature agent-local" .-> adam
  bin -. "feature surface-agui" .-> surfagui
  bin -. "feature surface-mcp" .-> surfmcp
  bin -. "feature surface-thread-tools" .-> surftt
  bin -. "feature surface-thread-tools" .-> token
  bin -. "feature tool-relay" .-> toolsmcp
  bin -. "feature tool-relay" .-> signed
  surfagui --> api
  surfagui --> app
  surfagui --> proj
  surfagui --> proto
  surfwh --> api
  surfwh --> app
  surfmcp --> api
  surfmcp --> app
  surftt --> api
  surftt --> app
  surftt --> token
  bin -. "feature surface-webhook" .-> surfwh
  ts --> api
  ts --> app
  ts --> surfagui
  e2e -.-> ts
  e2e -.-> pg
  e2e -.-> a2a
  e2e -.-> adam
  e2e -.-> api
  a2a -.-> ts
  chatkit --> proto
  embed -.-> chatkit
  api -.-> chatkit

  classDef planned stroke-dasharray: 5 5,fill:none
```

How to read it: an arrow points from a crate to a crate it depends on; a dotted arrow is a
dependency behind a Cargo feature, a dev-dependency (tests only), or a planned one. To keep it
readable the graph omits the `orch-core` edge of every crate but `orch-agui-proto` (which has no
`orch-*` dependency at all) and the `orch-ports` edge of the binary, the library root, the surface
crate and the test crates.
