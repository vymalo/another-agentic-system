# orchestrator (binary)

The orchestrator service: the composition root that wires the Postgres store,
the A2A adapter (and, with the feature `agent-local`, the local agents), the dispatcher, the inbox worker, the resource API and the interaction surfaces
chosen by `ORCH_SURFACES` into one stateless process. `ORCH_ROLE` says which
halves the process runs: the control plane, a worker, or both
([ADR 0015](../../../docs/architecture/09-architecture-decisions.md)).

## Where it sits

The only crate that depends on every adapter, and the only place that chooses
implementations
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)):
[`orch-store-postgres`](../../crates/store-postgres/README.md) for
`ThreadStore` and `Wakeup`, [`orch-agent-a2a`](../../crates/agent-a2a/README.md)
for `AgentClient` (and, with the feature `agent-local`, [`orch-agent-adam`](../../crates/agent-adam/README.md) for
in-process agents, routed by transport with `ByTransport`), [`orch-artifacts-fs`](../../crates/artifacts-fs/README.md) and
[`orch-artifacts-s3`](../../crates/artifacts-s3/README.md) for `ArtifactStore` (the files agents hand over; chosen by `artifacts.store`,
[ADR 0032](../../../docs/architecture/09-architecture-decisions.md)), [`orch-secrets-pg`](../../crates/secrets-pg/README.md) or [`orch-secrets-openbao`](../../crates/secrets-openbao/README.md) for `SecretStore` (a person's own credentials, sealed in the same Postgres, or kept in an OpenBao KV v2 mount; chosen by `secrets.store`, [ADR 0046](../../../docs/architecture/09-architecture-decisions.md), and used by [`secrets rewrap`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#the-command-secrets-rewrap) and, when `userToolServers.enabled`, by the service), [`orch-credential-broker`](../../crates/credential-broker/README.md) for `CredentialBroker` (built over the sealed store when `userToolServers.enabled` and the file has `secrets`; [`user_tools.rs`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#what-is-in-it)), the system clock and UUIDv7 ids. It has no logic of its own:
what the service does lives in [`orch-app`](../../crates/app/README.md) and
[`orch-api`](../../crates/api/README.md) and the surface crates
([`orch-surface-agui`](../../crates/surface-agui/README.md), [`orch-surface-mcp`](../../crates/surface-mcp/README.md)). Processes are stateless; the only
persistence is Postgres
([ADR 0001](../../../docs/architecture/09-architecture-decisions.md)).
The role enum (`Role`) and the supervisor (`Host`) are not ours: they come from
the `adam-host` crate of [adam-rs](https://github.com/vymalo/another-adam-rs),
a git dependency pinned to a full commit sha in `orchestrator/Cargo.toml`
(ADR 0015, decision 4); a PR bumps it. Without the feature `agent-local` it brings two crates into the
dependency tree, `adam-host` and `adam-error`, and nothing else from adam-rs: `cargo tree -p orchestrator -i adam-runtime`
finds nothing.
The configuration file is defined and validated by the pure crate [`orch-config`](../../crates/config/README.md); this
binary reads the file, the environment and the secret files and builds its own `Config` from them
([below](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#the-configuration-file)). Configuration is the composition root's input, not a port
([ADR 0034](../../../docs/architecture/09-architecture-decisions.md), decision 5).
Running it, the container image, configuration and shutdown are documented in
[`orchestrator/README.md`](../../README.md); the design is in
[`docs/orchestrator.md`](../../../docs/orchestrator.md).

`links.rs` builds the flow that links a person's GitHub account ([`orch-link-github`](../../crates/link-github/README.md), `LinkFlow`). It runs only when `links.github` is configured. It seals the tokens in the store `secrets` names. It keeps the link rows and the pending authorizations in the thread store's Postgres. Only `all` and `control-plane` build the flow. Every role reads the link rows, so an agent that lists `identity/v1` is told the account a person linked.

`push.rs` builds the sealed vault of push devices (`orch_app::DeviceSettings`) and derives the VAPID public key. It runs only when `push` is configured. It needs the Cargo feature `push-webpush` (on by default; a build that drops it refuses the section, exit 78). It seals the addresses in the store `secrets` names. It also builds the Web Push sender (`orch_app::Delivering` over `orch_push_webpush::WebPushSender`) that the dispatcher sends through. `all`, `control-plane` and `worker` build it: the routes need it for devices and presence, the dispatcher for sending.

The person's files (ADR 0128, amended) sit beside the artifacts. `ConfiguredFiles` builds the `PersonFiles` adapter over the
same directory or bucket, with the same credentials and prefix, in a `files/` folder. It has no setting of its own. With no
`artifacts` section, every call to it is refused.

## The model endpoint

`models.endpoints.default.baseUrl` is the model gateway (up to `/openai/v1`). The binary holds no model key. Setting
`ORCH_MODEL_API_KEY`, or naming `apiKey` in the file, stops startup (ADR 0123). The orchestrator signs each utility call in process
with its own leaf (`leaf`, ADR 0126). With no leaf source it makes no call and says so at start. The run-lease broker's credentials are
`NoCredentials`, so its model-lease route lends none.

## The orchestrator's own leaf

`leaf.source` is `none` (the default), `issuer` or `files` ([the reference](../../../docs/api/config/agents/leaf.md#leaf)). `main` first
makes the process undumpable (`PR_SET_DUMPABLE` 0 on Linux). Then `orch-leaf` asks the source for a leaf of kind `orchestrator`. It
renews the leaf at two thirds of its life, with a new key. The key stays in memory. With a source, `/readyz` is 503 until the first
leaf arrives and after the last one ended.

## The agents' listener

With `server.agentListener` the process binds a second port that serves the thread tools and nothing else
([ADR 0122](../../../docs/architecture/09-architecture-decisions.md), [the reference](../../../docs/api/config/the-internal-listener-the-run-routes/the-internal-listener-the-run-routes-6.md#the-agents-listener)),
and `server.listen` stops serving them. Only a process that serves routes binds it, and it drains with the control plane.
The log line `the agents' listener serves the thread tools` carries its `addr`. `tests/agent_listener.rs` holds it. A file
in an edge mode with the thread tools and no such listener exits 78. So does a file with `auth.edge`. Against a database,
the thread tools answer on the agents' port and are a `404` on the API's.

With `server.agentListener.tls` (`certFile`, `keyFile`) the agents' port speaks TLS. `src/tls.rs` reads the PEM files before it binds the port,
and a file it cannot use exits 78 and names the key. It runs each handshake in its own task with a 10-second limit and offers
`http/1.1`. It asks for no client certificate. Its tests build a CA and a leaf with `rcgen` and call the listener with `reqwest`.
The start line of the listener carries `tls=true`.

## The command `owners report`

```text
orchestrator owners report [--config <file>]
```

The binary's fifth command (ANR-1523, the dry run of the owner-key migration, ANR-1517 / ANR-Q181). It reports, for **every relation of the schema with an `owner` column**, how many of its rows the e-mail -> `sub` map (`owner_sub_map`, migration `0041`) holds, and every owner the map does not hold, with how many rows each relation names them in. It **moves nothing and writes nothing**, so it is safe on a live database: run it before the migration (ANR-1524) and decide the owners it names (keep, erase, a support procedure).

**The configuration.** `--config` (or `ORCH_CONFIG_FILE`) and `--log-format` are the shared flags; **only** `database.url` is checked and read, as `usage backfill` does. It applies the store's migrations first, so a database that has not run the service has the table and the two read-only functions.

**The map.** `owner_sub_map (email text PRIMARY KEY, sub text NOT NULL)` is operator data: load it from the identity provider's export (an `INSERT`, or a file the operator's own tooling writes). No row is guessed, and two addresses may share one `sub` (one person), which the migration merges. Load `sub` **as the orchestrator reads the claim**: trimmed and lower-cased (the JWT adapter's normalization), so the owner the migration writes is the one a request names.

**The report** is stdout: one line of JSON. `relations` is one entry per owner column (`relation`, `total`, `mapped`, `unmapped`), `unmapped` one per owner the map does not hold (`owner`, `relation`, `rows`), and `complete` is true only when `unmapped` is empty.

```json
{"complete":false,"relations":[{"relation":"threads","total":12,"mapped":10,"unmapped":2}],"unmapped":[{"owner":"old@example.com","relation":"threads","rows":2}]}
```

| Exit | Meaning |
|---|---|
| `0` | the map holds every owner: the migration can move every row |
| `2` | a usage error (clap): an unknown flag, `owners` alone, a flag of the service, `--print-config` |
| `69` | the database could not be reached or failed: run it again |
| `70` | the history of the store's migrations does not match this build, or another internal error |
| `75` | nothing failed, but some owners have no `sub` (`complete` is `false`): decide them and run it again |
| `78` | the configuration (no file, a database URL that does not resolve) |

## The command `owners migrate`

```text
orchestrator owners migrate [--revert] [--allow-unmapped] [--config <file>]
```

The owner-key move itself (ANR-1524, ANR-1517 / ANR-Q181): every relation with an `owner` column, from the e-mail to the identity provider's `sub`, through `owner_sub_map` (migration `0041`). **Operator-driven**: nothing moves at boot (the map is operator data that arrives after the schema, and the relations include the secrets store's tables, which its own migrator creates). It reads only `database.url`, applies the thread store's migrations, then runs `orch_owner_move()` (migration `0042`) in **one transaction**: a failure moves nothing, and a second run moves nothing (the owners are no longer e-mails).

**Before it runs.** Start the service once (with `secrets` configured, if the deployment has one) so the secrets store's tables exist: the move goes through the relations the schema has, and it cannot create another store's tables. Then `orchestrator owners report`; while any owner has no `sub` the command **refuses** (exit `75`, printing the report) unless `--allow-unmapped` says the operator has decided those rows. A row whose owner is not in the map is left as it is, and the JSON's `left` lists it.

**The revert.** `--revert` reads the map the other way. It is **refused** (exit `70`) when one `sub` has more than one e-mail in the map: two addresses of one person were merged by the move, and a revert cannot say which row was whose. Narrow the map to one e-mail per `sub` and run it again.

**The report** is stdout: one line of JSON. `moved` is one entry per relation (`relation`, `moved`), `total` the rows moved in all, and `left` the owners a move left as they were (`--revert` has none).

```json
{"reverted":false,"moved":[{"relation":"threads","moved":10}],"total":10,"left":[]}
```

| Exit | Meaning |
|---|---|
| `0` | the move (or its revert) ran |
| `2` | a usage error (clap): an unknown flag, `owners` alone, a flag of the service, `--print-config` |
| `69` | the database could not be reached or failed: run it again |
| `70` | the revert met a `sub` with more than one e-mail, the migrations do not match this build, or another internal error |
| `75` | nothing moved: some owners have no `sub` (the report is printed), decide them or pass `--allow-unmapped` |
| `78` | the configuration (no file, a database URL that does not resolve) |

## See also

[`orch-app`](../../crates/app/README.md),
[`orch-api`](../../crates/api/README.md),
[`orch-e2e`](../../crates/e2e/README.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- What is in it
- Environment
- The command `artifacts migrate`
- The command `secrets rewrap`
- The command `usage backfill`
- The command `search backfill`
- Features
- Surfaces
- Tests

## `person` (ADR 0064, slice 2)

`config/person.rs` builds the `IdentityIssuer` from a valid `person` section and refuses a key that is no Ed25519 key at startup, naming the key. The issuer goes to the A2A adapter (`a2a_config`), the policy to `AppConfig.identity`, and the public keys to the thread-tools surface (`thread_tools_routes`). Its `Debug` shows key ids and never a key.

`cloud_agents.rs` reads `cloudAgents` (ADR 0131) into an offer: the models, the tool servers and their labels, and the optional limit by tier. It builds the service of a person's own cloud agents over `PgCloudAgents`, `StampTier` and the platform adapter. That adapter is `PlatformProvisioner`, built with the folder form and the models of `cloudAgents`. Only `all` and `control-plane` build it.
