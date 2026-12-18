# The orchestrator's configuration file

> **Status: built (PR S9 of plan 10, 2026-10-02; the `artifacts` section by S10; `auth.mode`, `auth.jwt` and `server.environment` by S14; `auth.roles` and `auth.defaultRole` by S15; the `models`, `tasks` and `ui` sections by S18; the `toolServers` section by slice 8, [ADR 0024](../architecture/09-architecture-decisions.md); the `secrets` section by slice 3 of [ADR 0046](../architecture/09-architecture-decisions.md), 2026-10-14).** The decision is
> [ADR 0034](../architecture/09-architecture-decisions.md) (the file, secrets by reference,
> validation, migration), [ADR 0035](../architecture/09-architecture-decisions.md) (the `models` and `tasks` sections),
> [ADR 0032](../architecture/09-architecture-decisions.md) (the `artifacts` section) and
> [ADR 0033](../architecture/09-architecture-decisions.md) (the `auth` section, its roles, and `server.environment`).
> The loader builds every key marked **now** (crate [`orch-config`](../../orchestrator/crates/config/README.md), the
> loader in [`orchestrator/bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#the-configuration-file));
> a key marked **reserved** belongs to the PR named beside it and is refused (exit 78, naming that PR and ADR) until it
> lands. The JSON Schema is [`config.schema.json`](config.schema.json). [`GET /api/config`](config/every-key-continued-3/get-apiconfig.md#get-apiconfig) serves the
> `ui` section.
> The environment variables of
> [`orchestrator/bin/orchestrator/README.md`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#environment) still work in
> this release, over the file.

One YAML file, named by `ORCH_CONFIG_FILE` (or `--config <path>`), read once at startup. It configures the
orchestrator only: the web has no configuration and no secrets ([architecture](../architecture.md)), and reads the
public `ui` subset of this file from [`GET /api/config`](config/every-key-continued-3/get-apiconfig.md#get-apiconfig).

## Rules

- **`version: 1`** is required. Another value, or none, is exit 78 ("this build reads version 1").
- **Unknown keys are errors** (`deny_unknown_fields` on every struct; the schema says `additionalProperties: false`).
- **A secret is a reference**, never a value: `{ env: NAME }` (the variable must be set and not empty) or
  `{ file: /run/secrets/name }` (read at startup, at most 64 KiB; one trailing `\n` or `\r\n` is cut; an `{ env }`
  value is trimmed, as a `tokenEnv` value is today). A plain string where a secret goes is exit 78: `database.url: a secret is a reference: { env: NAME }
  or { file: PATH }`. The message never carries a value.
- **A URL may be a reference too**, where a deployment keeps an address out of git: `models.endpoints.<name>.baseUrl` is
  the URL as text, as ever, or `{ env: NAME }` or `{ file: PATH }`, read at startup by the rules of a secret above. The value
  read is then checked as a written one is (`http` or `https`, a host), under the same key
  (`models.endpoints.<name>.baseUrl: expected an http:// or https:// URL, like https://api.example.com/v1`), and an
  error never carries it. A URL is **not one of the fifteen secrets** ([ADR 0034](../architecture/09-architecture-decisions.md)):
  `--print-config` shows the reference, a log line names the reference in place of the address, and nothing redacts it as a
  credential. A plain string keeps working unchanged. `ORCH_MODEL_BASE_URL` stays text.
- **Relative paths** (`agents.file`, `mcp.tokensFile`, a secret's or a prompt's `file`) are relative to the directory
  of the configuration file.
- **A prompt is read once, at startup.** `tasks.<task>.system` is `{ inline: TEXT }` or `{ file: PATH }`; a file is
  read through the same door as a secret's (UTF-8), and a change needs a restart. With the space around it cut it is 1
  to 4096 bytes: empty or longer is exit 78, naming the key and the file, never the text. A prompt is not a secret,
  and `--print-config` shows it as the reference the file has (`{ file: prompts/title.md }`), never the text.
- **No value in an error.** A message names the key path, what is wrong and what is allowed, never a value of the
  file, the environment or a secret file.
- **A key repeated in one mapping is an error**, never "the last one wins".
- **Every error at once.** A YAML syntax error is reported alone (nothing after it can be read). Otherwise each pass
  lists all of its errors, each with its key path, then the process exits 78: the shape errors (unknown or reserved key,
  wrong type, missing required key, a value out of range or not allowed, a plain string as a secret), and, when there
  are none, the rule errors (a URL, a cross-key rule such as "both or neither of `threadTools.url` and `secret`", a
  secret that cannot be read) and then the rules of the gate against the agents, the surfaces and features this build
  has, the agents file and the MCP tokens, which are checked one at a time. A pass runs only when the one before it found
  none: a rule cannot be checked on a value that is not there.
- **Anchors and aliases** are resolved by the parser and merge keys (`<<:`) are applied before validation; a YAML tag
  (`!something`) is an error.
- **A key that selects an implementation** (`artifacts.store`, `secrets.store`, `auth.mode`, a surface in `server.surfaces`) names only what this build compiled in; anything else is exit 78 naming the Cargo feature, as
  `ORCH_SURFACES` does today.
- The JSON Schema of the file is generated from the Rust types (`schemars`) and committed at
  [`docs/api/config.schema.json`](config.schema.json); a test fails when the types and the committed file differ
  (regenerate with `UPDATE_SCHEMA=1 cargo test -p orch-config --test schema`, as the goldens do with `UPDATE_GOLDEN=1`).
  Editors can validate against it. An optional key is simply optional in it: a key written with nothing after it is a
  type error.
- **The variables over the file** (this release). A flag or its variable that is set wins over the file, which wins
  over the default, and the process logs one warning per variable naming the variable and the key (never the value).
  Each is read with its own parser first (`ORCH_STEPS_RECORD_IO=yes` is `true`, `ORCH_SURFACES` a comma list), and a
  value that does not parse is an error naming the variable. `ORCH_ROLE`, `ORCH_INSTANCE_ID`, `RUST_LOG` and
  `HOSTNAME` are logged at info. A variable that says what the file says, or that the file names as `{ env: NAME }`,
  overrides nothing. The `ORCH_MODEL_*` variables are the endpoint `default` (they add it to the file's other
  endpoints, or override its keys when the file has one of that name), `ORCH_TITLE_MODEL` is `tasks.title.model`
  (with `tasks.title.endpoint: default` when the file has none). A variable of a group whose first key is not set (a registry timeout with no registry URL, the
  model timeout with no base URL, a webhook age with no secrets) is read, and left out, as it always was.
- **A process that serves no routes** (`server.role: worker`) is not asked for the secrets of the routes it would not
  mount (`webhooks.*`), so one file serves a control plane and its workers; the secrets every role uses
  (`database.url`, the registry's, `threadTools`, the keys of `secrets`) are read by all.

## An example

```yaml [orchestrator.yaml]
version: 1
server:
  listen: 0.0.0.0:8080
  surfaces: [agui, mcp, thread-tools, webhook-generic, webhook-github]
  publicUrl: https://chat.example.com
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
  registry:
    url: https://platform.example.com/registry/v1/agents
    agentToken: { file: /run/secrets/registry-agent-token }
gate:
  require: [agent-checks, ci]
  ci: { required: [build] }
steps:
  recordToolIo: true
asks:
  maxDepth: 2
  maxPerJob: 16
  maxRunning: 4
  timeoutSecs: 1800
teams:
  approvalExpiry: 1800                # seconds a hand-off waits for the person, 60 to 86400
models:
  endpoints:
    default:
      baseUrl: https://gateway.example.com/openai/v1   # the model gateway; each call is signed with the leaf; no key (ADR 0123, ADR 0126)
    small:
      baseUrl: https://small.example.com/v1
      timeoutSecs: 10
tasks:
  title: { endpoint: small, model: small-model }
  description:
    endpoint: default
    model: small-model
    system: { inline: "Say in one or two sentences what the person wants and where it stands." }
    maxTokens: 160
    recompute: { minNewMessages: 4 }
  suggestions:
    endpoint: small
    model: small-model
    maxTokens: 200
ui:
  showDescriptions: true
  languages: [en-GB, fr-FR, gsw-CH, fur-IT]
  history: { initialTurns: 12, pageTurns: 20, windowed: true }
artifacts:
  store: fs
  fs: { root: /var/lib/orchestrator/artifacts }
secrets:                      # where a person's own credentials are kept (see "secrets"); absent: none are kept
  store: pg                   # or openbao, with `openbao: { address, mount, token, caFile }` instead of `pg`
  pg:
    keys: [{ id: k1, key: { file: /run/secrets/user-secrets-key } }]
    current: k1
threadTools:
  url: http://orchestrator:8080
  secret: { file: /run/secrets/thread-tools }
person:                       # who the person is, as an agent is told it (see "person"); absent: no assertion is sent
  issuer: http://orchestrator:8080
  subjectKey: { file: /run/secrets/person-subject }
  signing:
    current: k1
    keys: [{ id: k1, key: { file: /run/secrets/person-signing-k1 } }]
sharing:                      # a thread shared by a revocable link (see "sharing"); absent: nothing is shared
  mode: internal
  secret: { file: /run/secrets/sharing }
retention:                    # how long data is kept (see "retention"); absent: 90 days for every class
  threads: { days: 90 }
  inboxDays: 90               # a number of days, or forever; not below 7 while a webhook is mounted
  agentJournalDays: 90
  filesDays: 90
  files: orchestrator         # or bucket: the bucket's lifecycle rule ages files out (needs artifacts.store: s3)
  orphanFilesDays: 90
  sweepIntervalSecs: 600
usage:                        # the usage ledger of the people (see "usage"); absent: 24 months kept, nothing priced
  retentionMonths: 24
  prices:
    currency: EUR
    models:
      - provider: openai
        model: glm-5.3
        input: "0.40"         # per million tokens, a decimal string, never a YAML number
        cachedInput: "0.10"
        output: "1.60"
    sandbox:
      cpuCoreHour: "0.04"
      gibHour: "0.005"
mcp:
  tokensFile: mcp-tokens.yaml
  allowedHosts: [chat.example.com]
auth:
  mode: jwt
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [oauth2-proxy-client-id]
    rolesClaim: realm_access.roles
  defaultRole: user           # the built-in user and admin (see "Roles and permissions")
webhooks:
  generic:
    secrets: [{ env: WEBHOOK_GENERIC_SECRET }]
  github:
    secrets: [{ env: WEBHOOK_GITHUB_SECRET }]
toolServers:                  # what a person may attach to a conversation (see "toolServers")
  - id: websearch
    name: Web search
    description: Search the web.
    url: https://search.example.com/mcp
    icon: data:image/svg+xml;base64,PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnLz4=
    bearer: { env: WEBSEARCH_TOKEN }
    tools: [search]
    agents: [chat, researcher]
    defaultFor: [chat]        # every new chat thread starts with it attached; ["*"]: every agent's new threads
```

`orchestrator --print-config` prints the configuration this process would run with (the file, the environment over it,
the defaults filled in), secrets as their references, and exits 0; with errors it lists them and exits 78. It opens no
connection. It reads the secrets' variables and files, as a start does, so it checks a file where it will run (any dummy
value does for a check elsewhere); the notes about variables that override the file go to stderr, the YAML to stdout.

`orchestrator artifacts migrate --from fs --to s3 --fs-root <dir> [--dry-run] [--allow-empty]` ([ADR 0058](../architecture/09-architecture-decisions.md) A5.4) is the binary's one command; with none the process is the service. It reads this file too,
but **only the `artifacts` section and its two credentials** (`store: s3` is required; `artifacts.s3.accessKeyId` and `secretAccessKey` are the only secrets resolved; the rules the service applies to that section and that need nothing outside it (the download and presign settings, the public endpoint, the limits an upload needs) are applied too; the database, the agents and every other section are neither checked nor read, and Postgres is never opened). `--config` and `--log-format` may come before the command.
Its flags, report and exit codes are in [`bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#the-command-artifacts-migrate).

`orchestrator secrets rewrap` ([ADR 0046](../architecture/09-architecture-decisions.md), slice 3) re-seals the stored secrets under the current key, after a key was made current. It reads this file too, but **only `database.url` and the `secrets` section with its keys** (the section is required, and `secrets.store` must be one this build has, else exit 78; every other section is neither checked nor read). Its report and exit codes are in [`bin/orchestrator`](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/bin/orchestrator/README.md#the-command-secrets-rewrap).

## More of this page

These sections are on pages of their own:

- [The local profile (`--profile local`)](config/the-local-profile-profile-local/the-local-profile---profile-local.md#the-local-profile---profile-local)
- [Every key](config/every-key/every-key.md#every-key)
- [The internal listener (the run routes)](config/the-internal-listener-the-run-routes.md)
- [agents](config/agents.md)
- [Every key (continued)](config/every-key-continued.md)
- [Every key (continued)](config/every-key-continued-2.md)
- [provisioner](config/provisioner.md)
- [cloudAgents](config/cloud-agents.md)
- [dacPlaneProvisioner](config/dac-plane-provisioner.md)
- [userToolServers](config/usertoolservers.md)
- [sharing](config/sharing.md)
- [person](config/person.md)
- [links](config/links.md)
- [push](config/push.md)
- [account](config/account.md)
- [toolServers](config/toolservers.md)
- [The edge's stamp](config/the-edge-s-stamp.md)
- [Roles and permissions](config/roles-and-permissions.md)
- [Every key (continued)](config/every-key-continued-3.md)
- [`GET /api/config`](config/every-key-continued-3/get-apiconfig.md#get-apiconfig)
