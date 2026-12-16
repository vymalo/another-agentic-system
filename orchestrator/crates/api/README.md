# orch-api

The HTTP edge of the orchestrator is an axum 0.8 router whose identity layer asks the `Authenticator` port. It has RFC 9457 problems, the handlers of the resource API (agents, thread list and details, export, cancel) and health, over `orch_app::App`. Interaction surfaces plug into it, and
`health_router` serves health alone.

## What is served: `/rpc`, and what stays a route

Since 0.18 the chat API is served **only** as CrateStack procedures ([ADR 0125](../../../docs/architecture/09-architecture-decisions.md)):
[`orch-rpc`](../rpc/README.md) serves `schema/chat.cstack` at `/rpc/...` behind the identity layer. It serves `schema/public.cstack` at `/public/rpc/...` behind the public routes' rate limit, with no identity. The handlers of this crate (and of the surfaces) are the implementation. `router_with_surfaces` builds them into an **internal** router that is never served. Each procedure sends it the request its handler serves, in process. Every `/api/*` and `/agui/*` route is gone from what is mounted, but eight:

| Stays plain HTTP | Why |
|---|---|
| `/healthz`, `/readyz`, `/metrics` | a prober and a scraper call them |
| `oauth::CALLBACK_PATH`, the client metadata document | an authorization server and a browser call them, not a client of the API |
| `/.well-known/api-catalog` | discovery (RFC 9727), read before a client has a token |
| the machine routes (webhooks, `/mcp`, the thread tools of the agents' listener) | another system's protocol, behind its own guard |

Since 0.33 the files are **procedures** ([ADR 0133](../../../docs/architecture/09-architecture-decisions.md)). That covers the export,
the three artifact downloads, the upload of a person's file and a person's own files (ADR 0128, amended). The procedures are
`exportThread`, `readArtifact`, `readSharedArtifact`, `readPublicSharedArtifact`, `uploadAttachment`, `uploadFile`, `readFile`,
`deleteFile` and `deleteThreadFiles`. Their
handlers live in `src/export.rs`, `src/artifacts.rs`, `src/attachments.rs` and `src/files.rs`, and sit behind the procedures like the
others. A file leaves as a stream of `FileFrame` and arrives as `Bytes`; the contracts are
[`docs/api/files.md`](../../../docs/api/files.md) and [`docs/api/attachments.md`](../../../docs/api/attachments.md). Each handler calls
`orch-app`, which decides the permission, the owner, the size and the type. The tests are in `tests/files.rs`, `tests/attachments.rs`,
`tests/artifacts.rs` and `tests/downloads.rs`.

`listThreadArtifacts` (`GET /api/threads/{threadId}/artifacts`, `artifacts::list_artifacts`) lists the files a thread's log names, by name, with their versions
([`docs/api/artifact-versions-v1.md`](../../../docs/api/artifact-versions-v1.md)). `App::thread_artifacts` reads and folds the log. The tests are in `tests/thread_artifacts.rs`.

Layers: the identity layer wraps `/rpc`, and `client_version::require_minimum` is outside it. CrateStack negotiates CBOR, JSON and compact keys itself. The public side is `/public/rpc`. Its forwarded requests pass through `shared::guard` with the path of the handler. The limiter keys a link by the token in that path, and puts the stream permit in the request. So a call is charged once. Every answer at `/rpc/...` is
`Cache-Control: private, no-store`.

`/api/schedules` (`schedules.rs`): a person's schedules, four routes, every answer `private, no-store`, no word of a prompt logged. See `docs/api/schedules-v1.md`.

TODO @sse
`POST /api/schedules` takes an optional `source` (`orchestrator` or `agent`); the 422 codes `agent_schedules_not_offered` and `agent_refused` come from `ScheduleRefusal`. The record carries `state`, `stoppedReason`, `stoppedAt`, `lastRefusal` and `lastRefusalAt`. `/metrics` lists `schedules_stopped_total{reason}`, `schedules_held_total{reason}` and `schedules_fired_total`, and the API key counters `api_keys_created_total{roles_mode}`, `api_keys_revoked_total` and `api_key_auth_total{result}`; [every metric](../../../docs/api/metrics.md). `tests/schedule_stopping.rs`.
`POST /api/schedules` takes an optional `source` (`orchestrator` or `agent`); the 422 codes `agent_schedules_not_offered` and `agent_refused` come from `ScheduleRefusal`. The record carries `state`, `stoppedReason`, `stoppedAt`, `lastRefusal`, `lastRefusalAt` and `pausedByBlock` (`App::schedules_paused_by_block`: the caller is blocked and the schedule is active); `/metrics` lists `schedules_stopped_total{reason}` and `schedules_held_total{reason}`. `tests/schedule_stopping.rs`.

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

## Parts of a message

`AppError::Attachment(AttachmentRefusal::PartsOff)` is a `422` with the code `parts_unavailable` and no `Retry-After`: the same run is refused until `chat.parts` is switched on ([`message-parts-v1.md`](../../../docs/api/message-parts-v1.md)). `GET /api/agents` lists `inputModes` for an agent whose card lists `file-refs/v1`. `src/problem.rs` holds the mapping.

## The agents' listener

`agent_router(surfaces)` builds the router of the agents' own port (`server.agentListener`,
[ADR 0122](../../../docs/architecture/09-architecture-decisions.md)). It serves the machine routes of the surfaces and
nothing else, at the root. It has the body limit, tracing and request ids of every served router. It has no identity layer, so a
stamp or an identity header sent there is never read; each surface's own guard is the only check. Every other path
is the `404` problem. `tests/agent_router.rs` holds it.

`/metrics` also lists `retention_removed_total{class}`, one sample per class of data a retention sweep removes and no other label (ADR 0094, R8; `tests/sharing.rs` scrapes it).

`GET /api/me/usage` answers the month split by client kind (`clients`). `/metrics` adds `threads_created_total{client}` and
`user_messages_total{client}`. Once the identity layer accepts a request, its span records `client_kind`. Each says the kind
the edge stamped or `unknown`, never the device ([ADR 0119](../../../docs/architecture/09-architecture-decisions.md)).
`tests/usage.rs` holds the split.

`GET /api/me/usage/breakdown?month=&by=day|kind|conversation|agent&limit=` cuts the same month one way (`getMyUsageBreakdown`). It has no
owner parameter, asks for an identity and no role, and is never cached. `by` is required, `limit` is 1 to 200 (50 when absent). A
conversation's title is read from the thread, only from the caller's own, and the tasks of erased threads are one group with no
thread. `tests/usage.rs` holds it.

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

## A person's own links (ADR 0064)

`src/links.rs` holds the handlers behind the procedures `listMyLinks` (`GET /api/me/links`), `startGithubLink` (`POST /api/me/links/github`), `completeGithubLink` (`POST /api/me/links/github/complete`) and `deleteGithubLink` (`DELETE /api/me/links/github`). They are served as procedures, not as REST. The owner decided so on 2026-12-12. The handlers stay unmounted, like every other handler of the chat API. `start` is limited to ten a minute per person in each process. `complete` and `delete` run in a task of their own, so a client that hangs up cannot leave a link half done. The bodies carry a one-time `code` and `state`, so they are read without serde's messages and every refusal of a body is a fixed sentence. Every answer is `no-store`. `AppError::Link` is a 404 (`unknown_flow` or not configured), 409 `account_taken`, 422 (`redirect_not_listed`, `no_refresh_token`, `authorization_refused`) or 503 with `Retry-After`. The tests are in `tests/links.rs`.

## A person's own push devices (ADR 0077)

## A person's own API keys (ADR 0083)

`src/api_keys.rs` holds the handlers behind `listMyApiKeys` (`GET /api/me/api-keys`), `createApiKey` (`POST /api/me/api-keys`) and `revokeApiKey` (`DELETE /api/me/api-keys/{keyId}`). The key is in the answer of `createApiKey` and in no other. The answer of `listMyApiKeys` also carries `followRolesMaxAgeHours` (`auth.followRoles.maxAgeHours`) where the deployment keeps roles. No body or answer is logged, and every answer is `no-store`. The codes are `api_keys_disabled` (404), `too_many_api_keys` (409), `scope_not_grantable` and `follow_roles_unavailable` (422) and `api_keys_unavailable` (503). `tests/api_keys.rs` runs them over HTTP.

A key is also a credential. `src/auth.rs` sends `Authorization: Bearer ak_…` to `App::authenticate_api_key` instead of the token authenticator, with the call boxed. A bad key is a 401 `invalid_token` with one fixed detail, and a store that is down is a 503. The key needs no DPoP proof. `tests/api_key_auth.rs` runs this over HTTP and [API keys as credentials](../../../docs/api/api-keys.md) says it for readers.

`require_identity` also asks `App::record_person_roles` after it authenticated a request, boxed like the key's check. It records the roles of a person's own credential. It never records those of a key or of a credential with no roles. A failure there does not fail the request. `tests/person_roles.rs` runs it over HTTP.

`src/devices.rs` holds the handlers behind the procedures `listMyDevices` (`GET /api/me/devices`), `registerDevice` (`POST /api/me/devices`) and `deleteDevice` (`DELETE /api/me/devices/{deviceId}`), served as procedures (ADR 0133). Slice N3d adds `sendTestPush` (`POST /api/me/devices/{deviceId}/test`). `TEST_PUSH_LIMITS` limits it per person to five, then one every 12 s, with 429 `rate_limited`. It also adds `getNotificationSettings` and `putNotificationSettings` (`/api/me/notification-settings`). Then `getNotification` (`GET /api/me/notifications/{notificationId}`: the caller's own, a 404 for another person's and after expiry). Last come `getThreadNotifications` and `putThreadNotifications` (`/api/threads/{threadId}/notifications`). The body of a registration holds an endpoint and two keys. It is read without serde's messages. An unknown member is refused without being named. Every refusal of a body is a fixed sentence. No answer holds an address. `AppError::Device` is a 404 `notifications_disabled`, 409 `too_many_devices`, 422 (`invalid_endpoint`, `channel_unavailable`, `invalid_level`, `invalid_language`), 409 (`no_sealed_address`, `device_gone`, `push_refused`) or 503 (`notifications_unavailable`, `push_unavailable`) with `Retry-After`. `getConfig` gains `notifications: {channels, vapidPublicKey}` when the deployment sends push. The tests are in `tests/devices.rs`.

## Erasing an account (ADR 0098)

`src/handoffs.rs` holds the handler behind the procedure `decideHandoff` (`POST /api/threads/{id}/handoffs/{n}`), the owner's answer to a team's hand-off (ADR 0074). It is served as a procedure and the handler stays unmounted, like the others. The body is read without serde's messages, so no refusal quotes a note. A note goes only with `edit` and members only with `redirect`. The refusals are a 404, a 422 (`not_team_thread`, `bad_redirect`), a 409 (`no_pending_handoff`, `stale_handoff`) or a fixed-sentence 400. The tests are in `tests/handoffs.rs`.

`src/checkpoints.rs` holds the handler behind the procedure `decideCheckpoint` (`POST /api/threads/{id}/checkpoints/{n}`), the owner's answer to a team's checkpoint (ADR 0074). It is served as a procedure and the handler stays unmounted. The body is `{decision: "continue"}` and nothing else, read without serde's messages, so no refusal quotes a word. The refusals are a 404, a 422 `not_team_thread`, a 409 (`no_pending_checkpoint`, `stale_checkpoint`) or a fixed-sentence 400. The tests are in `tests/checkpoints.rs`.

`src/account.rs` holds the handler behind the procedure `deleteAccount` (`DELETE /api/accounts/{account}?confirm=`). It is served as a procedure, not as REST: the owner decided so on 2026-12-12, and the ADR's REST route is the handler behind it. The handler stays unmounted, like every other handler of the chat API. The erase runs in a task of its own, so a client that hangs up cannot leave an account half erased. Every answer is `no-store`. `AppError::Account` is a 400 `confirmation_mismatch` or a 409 `account_busy`. The request log writes the path and the query of the route as `…`, so the key is in no log line. `accounts_erased_total` counts the erased accounts and names nobody. The tests are in `tests/account.rs`.

## A person's own cloud agents (ADR 0131)

`src/cloud_agents.rs` holds the handlers behind the procedures `listMyCloudAgents` (`GET /api/cloud-agents`), `getCloudAgentOffer` (`GET /api/cloud-agents/offer`), `createCloudAgent` (`POST /api/cloud-agents`), `updateCloudAgent` (`PUT /api/cloud-agents/{id}`) and `deleteCloudAgent` (`DELETE /api/cloud-agents/{id}`). The handlers stay unmounted, like every other handler of the chat API. A create, an update and a delete run in a task of their own. Every answer is `no-store`. `AppError::CloudAgent` answers one of these:

- 404 `cloud_agents_off` or `cloud_agent_not_found`.
- 422 `cloud_agent_invalid`, with `field` and `rule` (`empty`, `too_long`, `control_character`, `line_break`, `not_offered`, `too_many`, `format`, `duplicate`, or `frontmatter`). `frontmatter` means the instructions, or a skill's text, open a `---` frontmatter block. A skill's field is `skills[<index>].name`, `.description`, `.text` or `.files[<path>]`. A request body may hold twice the offer's `maxTotalBytes` of skills, and the offer answers `skills: {maxSkills, maxSkillBytes, maxTotalBytes}`.
- 409 `cloud_agent_limit`, with `limit` and `inUse`, or 409 `cloud_agent_busy`.
- 503 with `Retry-After` when the platform is unavailable.
- 500 for anything else.

The handlers pass no tier stamp yet (the `Principal` carries none), so a deployment with `cloudAgents.limit` gives everybody the `unknown` limit. The tests are in `tests/cloud_agents.rs`.

## The sign-up gate (issue #295)

`src/signup.rs` holds the handlers behind `createInvitation` (`POST /api/admin/invitations`), `listInvitations` (`GET /api/admin/invitations`), `revokeInvitation` (`DELETE /api/admin/invitations/{invitationId}`) and `redeemInvitation` (`POST /api/me/invitation`). The first three need `admin`. The token is in the answer of `createInvitation` and in no other. No body or answer is logged, and every answer is `no-store`. The codes are `signup_disabled` (404), `signup_closed` (403, from the gate when a person starts a run), `invitation_invalid` (403), `too_many_invitations` (409) and `signup_unavailable` (503). The operator's hook adds `signup_denied` (403) and `signup_hook_unavailable` (503). `tests/signup.rs` runs them over HTTP. The contract is [`docs/api/signup.md`](../../../docs/api/signup.md).

## The kill switch (issue #295)

`src/blocks.rs` holds the handlers behind `blockPerson` (`POST /api/admin/blocks`), `unblockPerson` (`POST /api/admin/blocks/lift`) and `listBlocks` (`GET /api/admin/blocks`). All three need `admin`. The person's key is in the body, never in the path. Every answer is `no-store`. The codes are `kill_switch_disabled` (404), `already_blocked` (409) and `kill_switch_unavailable` (503). `person_blocked` (403) comes from the check when a person starts a run and from the erasure of their account. `tests/blocks.rs` runs them over HTTP. The contract is [`docs/api/kill-switch.md`](../../../docs/api/kill-switch.md).

## A person's memory (ADR 0091, slice M1)

`src/memory.rs` holds the handlers behind `listMyMemories`, `createMyMemory`, `editMyMemory`, `deleteMyMemory`, `getMyMemorySettings` and `putMyMemorySettings` (`/api/me/memories` and `/api/me/memory-settings`). They need no permission: the owner is the caller. The body is read without serde's words, so a note never reaches an error. Every answer is `no-store`. The codes are `memory_disabled` (404), `invalid` and `too_long` (400), `too_many` and `too_many_agents` (409) and `memory_unavailable` (503). `tests/memory.rs` has the cases. [The page](../../../docs/api/memory-v1.md).

## The limit profiles (issue #282)

`src/profiles.rs` holds the handlers behind `assignProfile` (`POST /api/admin/limit-profiles/assign`), `unassignProfile` (`POST /api/admin/limit-profiles/unassign`) and `listProfileAssignments` (`GET /api/admin/limit-profiles`). All three need `admin`; the person's key is in the body. Without a `limits` section each answers 404 `limits_disabled`.

`importThread` (`POST /api/thread-imports`, `imports::import_thread`) reads the file as the body, stops at `MAX_IMPORT_BYTES` (`413`, `too_large`) and calls `App::import_thread`. The tests are in `tests/thread_import.rs`.

## Answer reports

`src/answer_reports.rs` holds the handler behind `reportAnswer` (`POST /api/answer-reports`). It answers 201 `{id}` with `thread.read`, and 404 for a cloud thread that is not the caller's. It answers 422 for a note over 500 characters or a missing or oversized text. It also answers 422 for an unknown `home` or `kind`, and for a thread id that does not match the home. `/metrics` adds `answer_reports_total{home,kind}`. [The page](../../../docs/api/answer-reports.md).
