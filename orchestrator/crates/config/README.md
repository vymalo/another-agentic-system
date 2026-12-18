# orch-config

The orchestrator's configuration file: the typed keys, the JSON Schema generated from them, the three-pass validation
that lists every error and never prints a value, and secrets by reference
([ADR 0034](../../../docs/architecture/09-architecture-decisions.md); every key is in
[`docs/api/config.md`](../../../docs/api/config.md)). **Pure**: it reads no file and no environment variable and starts no
thread. The binary reads the file and the environment and passes them in, as text and through a `Resolve`.

Configuration is the composition root's **input**, not a port ([ADR 0009](../../../docs/architecture/09-architecture-decisions.md)):
it decides which compiled-in implementation each port gets, so it has no trait and no testkit, and no implementation type
appears in its public types (an S3 bucket will be strings and a `SecretRef`). A developer with their own composition root
may use this crate or not.

## Where it sits

Depends on `serde`, `serde_json`, `serde_norway` (the YAML parser of the workspace,
[ADR 0034](../../../docs/architecture/09-architecture-decisions.md)), `schemars` and
`jsonschema` (the schema and its checker), `secrecy`, `thiserror` and `url`. It depends on no other crate of the
workspace. Used by [`orchestrator`](../../bin/orchestrator/README.md), which reads `ORCH_CONFIG_FILE`, lays the legacy
environment variables over the tree, and builds its own `Config` from the result.

## No error carries a value

A `ConfigError` is a key path and an `ErrorKind`; the kinds hold only what the program knows without the file (a bound
from the schema, the name of a variable or the path of a file taken from a reference, a line and a column). `jsonschema`'s
`Display` quotes the instance and is never used (the instance may be a secret that was pasted by mistake); a string where a
secret goes is "a secret is a reference: `{ env: NAME }` or `{ file: PATH }`"; a YAML syntax error is its line and column
only. `tests/config.rs::no_error_carries_a_value` feeds a recognisable secret into every kind of mistake and asserts it
is in no message.

## Retention

`retention` (ADR 0094) has one key per class of data. `retention.threads.days` is 1 to 36500. `agentJournalDays`, `inboxDays`,
`orphanFilesDays` and `filesDays` are a `RetentionAge`: a number of days from 1 to 36500, or `forever` (`RetentionAge::Forever`),
and 90 days when absent. `sweepIntervalSecs` is 1 to 86400 and defaults to 600. An age that is neither is a shape error at the key,
which quotes nothing. `inboxDays` below `INBOX_REDELIVERY_FLOOR_DAYS` (7) is a rule error while `webhook-github` or
`webhook-generic` is mounted, and it names the senders. `orphanFilesDays` below `ORPHAN_FILES_FLOOR_DAYS` (7), the life of a presigned upload URL, is a rule error too. `agentJournalDays` is swept since R4, `filesDays` since R5, `orphanFilesDays` since R6, `inboxDays` since R2. `retention.files` (`RetentionFiles`, R7) is `orchestrator` (the default) or `bucket`: the bucket's lifecycle rule ages files out and the orchestrator runs no age sweep. The file is refused unless `artifacts.store` is `s3`. The tests are `tests/retention.rs`.

## Removed keys

`models.endpoints.<name>.apiKey` (and `ORCH_MODEL_API_KEY`) were removed (ADR 0123): the orchestrator's own model calls carry the
person's signed prompt and no key. A document that names the key fails with `ErrorKind::Removed`, whose message says why and to
remove it.

## Secrets

`SecretRef` is `{ env: NAME }` or `{ file: PATH }` and nothing else; the file holds nothing more. `validate` resolves them
through `Resolve` (an environment variable that is unset or blank, a file that cannot be read, is empty or is over 64 KiB
is an error naming the key and the variable or path; a `{ file }` loses one trailing newline). A resolved `Secret` keeps its
reference beside its value, and every `Debug` of it, of `Secrets` and of `Validated` prints the reference. The
webhook secrets of a role that serves no routes are not resolved (a worker is not asked for secrets it would never use).

## The JSON Schema

`schemars` generates it from the types, and it is committed at [`docs/api/config.schema.json`](../../../docs/api/config.schema.json).
Every object has `additionalProperties: false`. The doc comment of a key is its description, so an editor shows it.
A test compares the generated schema with the file and fails on any difference.
Regenerate with `UPDATE_SCHEMA=1 cargo test -p orch-config --test schema` and review the diff.
The same test lists the secret fields of the schema and asserts they are the thirty the contract names.
They are:

* the eight of ADR 0034, and the two credentials of the S3 store (ADR 0032);
* those of `sharing`, `toolServers` and `secrets.pg.keys`, and `database.directUrl`;
* ADR 0080's `toolServers[].signing.key`;
* ADR 0084's `server.internal.token`, `server.internal.agents` and `server.internal.injector`;
* ADR 0108's `server.internal.meter`, then `secrets.openbao.token`;
* ADR 0064's `person.subjectKey`, `person.signing.keys[].key`, `person.agents.<id>.leaseKey` and `links.github.clientSecret`.

The same test asserts that the `ui` section reaches no secret reference.

## The `account` section (ADR 0098)

`account.erase` has three keys. `keepDays` is 1 to 36500, default 90, and `0` is not a value. `identityNote` is text of at most 500 characters. `pseudonymKeyEnv` is the name of the variable that holds the key the pseudonym is made with, at least 32 characters. The key is read with the secrets and is in no `Debug`. It is a name and not a `SecretRef`, so it is not one of the secrets the contract counts. The section is off when absent. `tests/account.rs` tests it.

## The `chat` section

`Chat` is the optional `chat` section (ADR 0128, [`config.md`](../../../docs/api/config/agents.md)). `chat.parts` is `true` by
default. Set to `false`, it refuses a run that names the parts of a message, with `parts_unavailable`. `tests/config.rs` holds the default and the
closed shape.

## The `catalog` section

`Catalog`, `CatalogApi` and `CatalogLink` are the optional `catalog` section ([ADR 0117](../../../docs/architecture/09-architecture-decisions.md),
[`config.md`](../../../docs/api/config/agents/steps-asks-models-tasks-ui-8.md#catalog)): the origin, the APIs, other catalogues and the cache age of
`/.well-known/api-catalog`. This crate holds the shape. The rules that read a link (an operator path, credentials, a
fragment) are `orch-api`'s, which the binary runs at start.

## The `cloudAgents` section

`cloudAgents.skills.maxSkillBytes` and `maxTotalBytes` set the sizes of a cloud agent's skills (default 256 KiB and 8 MiB; ADR 0131, amendment 14). `tests/cloud_agents.rs` pins the bounds.

A person's own cloud agents (ADR 0131), off when absent. It needs `provisioner`. Its optional `limit` sets a limit by the tier
the edge stamps, and needs an edge `auth.mode`. **No limit when `limit` is absent**: `tests/cloud_agents.rs` pins it. The
Every form carries `idleTimeout` (ADR 0132): `^[1-9][0-9]*[smh]$`, from `1m` to `24h`. A missing or out-of-range one is a config error (exit 78) naming `cloudAgents.forms.<kind>.idleTimeout`. `tests/cloud_agents.rs` pins the bounds. The
reference is [`docs/api/config/cloud-agents.md`](../../../docs/api/config/cloud-agents.md).

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- The three passes
- API at a glance
- Tests

## `person` (ADR 0064, slice 2)

`Config.person` holds the issuer, the subject key and the signing keys (1 to 8, one current). It also holds the lifetime (60 to 3600 seconds) and the claims of each agent. The rules are in `Checker::person`. It needs `threadTools`. The issuer is a base URL without a trailing slash. Key ids are unique. The subject key is at least 32 bytes and is not another purpose's key. Each signing key is a PKCS#8 PEM block. `Secrets.person_subject_key` and `person_signing_keys` hold the resolved values. Each agent may have a `leaseKey` (the last slice of ADR 0064). It is a secret of at least 32 bytes. It is never equal to another key of the file or to another agent's. It needs `links.github`. `Secrets.person_lease_keys` holds the resolved keys by agent id. `links.github.leaseTtlSecs` is 60 to 3600 (default 600). `leaseRenewMaxSecs` is 0 to 86400 (default 14400; 0 turns renewal off). `leaseRatePerMinute` is 1 to 600 (default 30). `leaseRateLimit.backend` is `memory` (default), `postgres` or `redis`. `leaseRateLimit.redis` goes with `redis` and with no other backend. It has a URL by reference, `cluster`, `caFile` and `prefix`. `Secrets.lease_rate_limit_redis_url` holds the URL. `tests/person.rs` lists each refusal.

## The `signup` section (issue #295)

`Signup` is `{ mode, inviteDays, hook? }`. Absent: the gate is off. Written, even as `{}`: `invite_only` for 14 days. The rules refuse `inviteDays` outside 1 to 90. They also refuse a deployment that names people by `sub` or by the edge, because an invitation is for an e-mail address. `signup.hook` is `{ url, secret, timeoutMs }`: `url` is `https`, `secret` is a reference of at least 32 bytes (`Secrets.signup_hook_secret`) and `timeoutMs` is 100 to 10000. It is refused when equal to the thread-tools or sharing secret. [The hook page](../../../docs/api/signup-hook.md) has the contract. `tests/signup.rs` has the cases.

## The `killSwitch` section (issue #295)

`KillSwitch` has no key. Absent: the switch is off. Written, even as `{}`: it is on. An unknown key is refused. `tests/kill_switch.rs` has the cases.

## The `memory` section (ADR 0091)

`PersonMemory` has no key. Absent: memory is off and no note is kept. Written, even as `{}`: it is on. An unknown key is refused. `tests/memory.rs` has the cases.

## The `limits` section (issue #282)

`Limits` holds `groups`, `profiles` and `rules`; a `LimitRule` is `{resource, window, max, appliesTo, onExceed, waitSecs}`. Absent: nobody is limited. It replaces `auth.defaultLimits` and `auth.roles.<role>.limits`, which are unknown keys now. `resource` is `runsAtOnce`, `messages`, `tokens`, `threads` or `fileStorage`; `threads` and `fileStorage` have no window and take `refuse` only. `rules.rs` checks that each rule fits its resource and names a role, group or person that exists. `tests/limits.rs` has the cases.
