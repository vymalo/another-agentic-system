# orch-ports

One trait per infrastructure boundary of the orchestrator, plus a conformance
testkit and in-memory implementations.

| `ThreadStore::user_messages(thread, after, limit) -> Vec<Event>` | the `user_message` events of a thread after `after`, oldest first: the one kind an asked agent is told about the person (`App::person_said`), which would otherwise read the whole log and drop all but a few (ANR-1701). **Provided**: the default pages through `list_events` and keeps the kind, so an implementer that has not written the query keeps compiling and answers the same, slower; every store of this repository overrides it against the `(thread_id, kind, seq)` index, which main's `0045_search_indexes.sql` already creates |

## Where it sits

`ChatRequest` carries the person's `SignedPrompt` (envelope and binding) and no run id; `ModelError` has `PromptExpired` and
`PromptInvalid` for the gateway's two 403 refusals (ADR 0123).

**The inbox sweep (ADR 0094, slices R2 and R3, breaking for implementers of `ThreadStore`).** Two new required methods. `delete_finished_inbox(before, limit)` deletes up to `limit` inbox rows that are `applied`, `expired` or `dead` and last changed before the cut. `delete_idle_watches(before, limit)` deletes the watches of a thread with no live job that was idle before it. Both return the count. Both are safe to repeat and safe on several replicas at once. `InboxItem` has a new field `updated_at` (breaking for code that builds an `InboxItem`). The store testkit has four new cases: `finished_inbox_rows_older_than_the_age_go_and_the_rest_stay`, `the_inbox_sweep_takes_one_batch_at_a_time`, `inbox_sweepers_at_once_remove_each_row_once` and `idle_watches_go_and_the_watches_of_a_live_job_stay`.

**`AgentAudience::Owner` and `AgentOwner::of` (ADR 0131, amendment 12, additive).** A person's own cloud agent has the audience `Owner(AgentOwner)`: only the person with that owner key meets it. `AgentOwner::of(&UserId)` is the owner key of a person, moved here from `Provisioning::owner_of` with the same bytes. A `match` on `AgentAudience` needs the new arm.

**`ChatModel::answer` and `ChatAnswer` (ADR 0065, amended 2026-12-12, additive).** `answer` returns the text with the tokens the endpoint said the call spent (`ChatAnswer { text, tokens: Option<TokenCounts> }`), for the person's usage. It is **provided**: the default is `complete` with no tokens, so an implementer outside this workspace keeps compiling and counts nothing. `orch-model-openai` overrides it. A count the endpoint did not give is never made up. `ScriptedModel` gains `then_answer_spending(text, input, output)` and `ModelStep::Counted` (a new variant: a `match` on `ModelStep` needs it). `ModelFixture` (the `ChatModel` testkit) has a new required method `will_answer_spending` and two cases, `the_answer_says_the_tokens_the_endpoint_said` and `an_answer_without_tokens_has_none`. The usage-ledger testkit has a new case, `small_jobs_are_rows_of_their_own_for_the_threads_owner`.


The **ports** of the ports-and-adapters split
([ADR 0009](../../../docs/architecture/09-architecture-decisions.md),
[`docs/orchestrator.md`](../../../docs/orchestrator.md)). `orch-app` and
`orch-api` are written against these traits; the adapters are separate crates:
[`orch-store-postgres`](../store-postgres/README.md) (`ThreadStore`, `Wakeup`)
[`orch-agent-a2a`](../agent-a2a/README.md) and [`orch-agent-adam`](../agent-adam/README.md) (`AgentClient`),
[`orch-registry-platform`](../registry-platform/README.md) (`AgentRegistry`),
[`orch-provisioner-platform`](../provisioner-platform/README.md) and [`orch-provisioner-dac-plane`](../provisioner-dac-plane/README.md) (`AgentProvisioner`),
[`orch-artifacts-fs`](../artifacts-fs/README.md) and [`orch-artifacts-s3`](../artifacts-s3/README.md) (`ArtifactStore`),
[`orch-tools-mcp`](../tools-mcp/README.md) (`ToolServerClient`). No
implementation type appears in a signature, and swapping happens at build time
in the composition root, not through runtime plugins. Depends on
[`orch-core`](../core/README.md).

**`ArtifactStore::has_lifecycle_rule` (ADR 0094, `retention.files: bucket`).** An optional call: whether the bucket has an enabled lifecycle rule, `Ok(false)` for none. The default answers `ArtifactError::Unsupported` (a directory has no bucket), `NoArtifacts` answers `NotConfigured`, and `MemoryArtifacts::with_lifecycle_rule` plays a bucket in tests. The orchestrator refuses to start in the bucket mode on anything but `Ok(true)`.

**`ScheduleStore` (issue #414, breaking for implementers).** The port that keeps a person's schedules. The owner predicate is in the store for `insert_schedule`, `get_schedule`, `list_schedules` and `delete_schedule`. The worker uses `due_schedules`, `claim_schedule` (a compare and swap on `next_due`, so one worker fires) and `bind_schedule_thread`. It is a supertrait of `ThreadStore`, so every implementer must add `impl ScheduleStore for X {}`: every method has a default that answers `Unsupported`. `schedule_store_conformance!` is its testkit. `MemoryStore` and `PgStore` implement it, SQLite does not.

**Agent-kept schedules (additive).** `ScheduleStore::agent_schedules` (default `Unsupported`) lists the rows of `ScheduleSource::Agent`; `Schedule` has a new field `remote` (breaking for code that builds a `Schedule`). `AgentClient` has two methods with defaults, `schedule_call` and `scheduled_firings`, that answer `AgentScheduleError::NotOffered` unless an adapter implements them; `ByTransport` forwards both. The in-memory `ScriptedAgent` plays an agent that keeps schedules (`keep_schedules`, `set_firings`). The store testkit has a new case, `an_agent_schedule_keeps_its_remote_id_and_is_never_due`.

**Message parts on the outbox (ADR 0128, additive).** `OutboxPayload::Delegate` and `::Steer` take `parts: Vec<orch_core::MessagePart>`
(`serde(default)`, omitted when empty, so an older row reads as none); `steer_as_delegate` keeps them. No adapter reads them
yet. A payload literal outside this workspace needs `parts: Vec::new()`. The store testkit has a new case,
`outbox_rows_keep_their_parts`, and `event_data_roundtrip` holds an event with parts and one without.

**A person's files and the send request (ADR 0128, amended; additive).** `SendRequest` gains `data: Vec<SendData>` (small JSON
parts) and `files: Vec<SendFile>` (a person's files, by `FileId`: no bytes, no link). Only a text message carries them. An
adapter delivers every one, or sends nothing and answers `Unsupported`. A struct literal outside this workspace needs
`data: Vec::new(), files: Vec::new()`. The conformance case `parts_are_carried_or_refused_never_dropped` pins this
(`AgentFixture::carries_parts`, `received_parts`). `ScriptedAgent` carries them (`parts_received`) and `set_input_modes` sets the `defaultInputModes` of a card. `orch-agent-a2a` carries them to a card that lists the type and, for a file,
`file-refs/v1`; `orch-agent-adam` refuses them until a later change maps them. `AgentCardInfo` gains `input_modes` (the card's
`defaultInputModes`; a literal needs `input_modes: Vec::new()`), `accepts_input` and the function `lists_media_type`.

`PersonFiles` is the new port for the files a person attaches. It is apart from `ArtifactStore`, which keeps an agent's files.
Its calls are `put`, `head`, `get` (with a `max`), `delete`, `copy` to another thread, `delete_thread` and `delete_account`.
The last two answer a count. Every call is keyed by `PersonFileKey`: `files/<hex(sha256(account id))>/<thread>/<sha256>`.
It is built from an `AccountSegment` and a `FileId` (`file-<thread>-<sha256>`, which names no account). Errors are
`ArtifactError`.

`NoPersonFiles` refuses every call (`NotConfigured`). `MemoryPersonFiles` is the in-memory store. `person_files_conformance!`
is the testkit. The account segment and the id have test vectors that the model gateway shares. The port is in
the `Ports` bundle as `Ports::Files` (`PortSet`'s tenth type parameter `F`, default `NoPersonFiles`, and its field `files`). The routes of `orch-api` and the delete, the erase and the fork of `orch-app` call it. The directory and S3 adapters are `FsPersonFiles` in `orch-artifacts-fs` and `S3PersonFiles` in `orch-artifacts-s3`.

**A person's own cloud agents (ADR 0131, additive).** `CloudAgents` makes, lists and deletes the cloud agents of one owner on the
platform. The platform keeps the form and counts the agents; a create carries the person's limit only when the deployment has one.
`CloudAgentsError` has a class for every variant: `Limit { limit, in_use }` is `Rejected`. `MemoryCloudAgents` is the in-memory
platform, and `cloud_agents_conformance!` is the testkit. `TierSource` answers a person's tier for that limit. `StampTier` reads it from
the edge's stamp, and `FixedTier` is the test double. Nothing uses them yet.

**Push notifications (ADR 0077, slice N2 of sys#384).** Two ports. `NotificationStore` keeps a person's devices (at most ten,
`MAX_DEVICES`), their settings, a level per thread, and the notifications that `orch_core::fold_notifications` makes. `PushSender`
hands one `Push` to one channel's service and answers `Ok`, `PushError::Gone` (drop the device), `PushError::Retry` (with the
service's own wait) or `PushError::Refused`. A device's address is a `DeviceAddress`. It is wiped when dropped and silent in `Debug`.
It is not a field of `Device`, and **the store never sees it** (slice N3b, the owner's decision of 2026-12-12). The application seals it in the
`SecretStore` under `SecretServer::device(id)` (`DeviceAddress::to_material`). The store keeps an `AddressDigest`: a keyed digest of
`(person, channel, address)` that the application makes. Every store call takes the person, and another
person's device or notification is `NotFound` or `None`. The same channel and digest again is the same device. The store keeps one notification per
`(thread, cause, kind)`, and a newer one of the same thread and class supersedes the older ones. A `Push` has ids and
counts and no word of the thread. `MemoryNotificationStore` and `MemoryPushSender` are the in-memory ones. The sender is also the mock push service.
`notification_store_conformance!` and `push_sender_conformance!` are the testkits; `tests/notification_kit_catches.rs`
shows each case failing on a fake that breaks its rule. `NotificationStore` is a supertrait of `ThreadStore` (slice N3):
`MemoryStore` holds a `MemoryNotificationStore` and delegates to it, and the Postgres and SQLite stores implement it.
Presence (slice N3c): `renew_presence`, `clear_presence` and `is_present` keep the lease of a device on a thread (`PRESENCE_LEASE` 45 s, `PRESENCE_RENEW` 20 s) in the store. A stream and the dispatcher may then be on different replicas. A device that is not the owner's is `NotFound` and writes nothing. `OutboxKind::Notify` and `OutboxPayload::Notify` (two ids) are the row of one push. `ThreadStore::enqueue_outbox` writes rows without touching the thread.
A new implementer of `ThreadStore` must implement it too. The device procedures are in `orch-app` and `orch-api`, and the dispatcher is in `orch-app`.

**Account links (ADR 0064, slice B1b-1).** `AccountLinks` keeps who linked which external account. It holds no secret.
Its calls are `get`, `put`, `mark_needs_relink` and `remove`. `put` links an account to a person and replaces the link they had
for that provider. `mark_needs_relink` acts only on the account whose id you give. One person has one link per provider.
One account links to one person, and a second person who offers it gets `AccountLinkError::AccountTaken`. `LinkProvider` is a
closed enum with one value, `GitHub`. `ExternalId`, `ExternalLogin` and `AccountLink` print nothing of the person, the id or the
login. `MemoryAccountLinks` is the in-memory store, `NoAccountLinks` refuses every call, and `account_links_conformance!` is the
testkit. `PgAccountLinks` (`orch-store-postgres`) and `SqliteStore` (`orch-store-sqlite`) implement it, and both run the testkit. 

**API keys (ADR 0083, `ApiKeyCreate`).** `ApiKeys` keeps the keys a person made for themselves: the SHA-256 digest, the last four characters, the name, the scopes and two times. No column holds a key. `insert` removes the person's expired keys, counts the rest and refuses past the cap. `revoke` deletes. `MemoryApiKeys` is the in-memory store and `api_keys_conformance!` is the testkit. `PgApiKeys` and `SqliteStore` implement it and run the testkit.

**Sign-up invitations (issue #295).** `SignupInvites` keeps the invitations of the sign-up gate. A row holds the SHA-256 digest of a token, the address it is for, its issuer and its expiry. It also records when and by whom it was redeemed or revoked. `redeem` is one atomic step that admits only the person whose key is the invitation's address, once. `revoke` ends the admission and keeps the row. `MemorySignupInvites` is the in-memory store and `signup_conformance!` is the testkit. `PgSignupInvites` implements it and runs the testkit. The embedded SQLite store has no sign-up gate and does not implement it.

**The link flow (ADR 0064, slice 3).** `LinkFlow` is the port of the flow that links an account: `begin`, `complete`, `unlink` and `status`, each with the provider and `now`. It owes four things. A `state` is the caller's: a foreign one is `UnknownFlow`, and the flow ends. Tokens must expire. One account links to one person. A revoke comes before the delete. No call hands a token out. `LinkFlowError` has no owner, state, code, token, id or login. The one adapter is `orch-link-github`, over the three stores above.

The tokens are not in this port. The `SecretStore` seals them under a second, closed kind of `SecretServer` key.
`SecretServer::link(provider)` has the text `link:github`, and `link_pending_flow` has `link:github#flow`. The text of every
earlier key is unchanged.

**Breaking for implementers.** `SecretServer::server_id()` is now an `Option`, because a link's key names no server.
`PendingAuthorizations::put` takes `target: impl Into<PendingTarget> + Send`, and a `&UserToolServerId` still converts.
`take` gives a `PendingAuthorization` whose `target()` is a `PendingTarget::Server` or a `PendingTarget::Link`. Its `server()`
is an `Option`, and `into_parts()` gives the target. The public callback of an MCP server treats the state of a link as an
unknown state. Both testkits gained a case for the link kind.

**Member bindings (ADR 0074).** `TeamBindingStore` keeps one A2A binding per `(thread, member)` of a team thread. A binding holds the agent, the context
the agent assigned (adopted once, ADR 0055), the task and its state. Two members of a thread never hold one context
(`Refused("context_taken")`), and a member keeps its agent until it is unbound (`Refused("member_agent_changed")`). It is not a
supertrait of `ThreadStore`. `MemoryStore`, `PgStore` and `SqliteStore` implement it, and `team_binding_store_conformance!` is its suite.

**Tool approvals (ADR 0135).** `SendContent::Approval { call_id, decision }` and `OutboxPayload::Approval` carry the person's decision to the waiting task by the call's id, never as words. An adapter that cannot send it typed refuses it (`Unsupported`). The scripted agent's `approve` script holds `call-1` as data.

## See also

[`orch-core`](../core/README.md), [`orch-app`](../app/README.md),
[`orch-store-postgres`](../store-postgres/README.md),
[`orch-agent-a2a`](../agent-a2a/README.md).

**`Principal.edge_client` (ADR 0119, additive):** the client the edge stamped on the request, set only by the edge-stamp authenticator (`orch-auth-edge`); `Principal::of` has none. A `Principal { .. }` literal outside this workspace needs `edge_client: None`. The usage ledger conformance case `the_month_is_split_by_the_kind_of_client` holds every store to the split by client.

**`UsageLedger::breakdown` (ADR 0065, amended 2026-12-11, a new required method):** `breakdown(owner, month, by, limit)` returns the person's month cut by day, kind, conversation or agent (`orch_core::UsageBreakdown`).
The groups of a cut add up to `month`. The tasks of erased threads are the one conversation group that names no thread. An implementer of `UsageLedger` outside this workspace adds the method.

**`UsageLedger::pseudonymise_erased` and `UsageLedger::sweep_kept` (ADR 0098, two new required methods):** `pseudonymise_erased(owner, pseudonym, keep_until)` puts the rows of `owner` that name no thread under `pseudonym`. It marks them to go at `keep_until`. A second call changes nothing. `sweep_kept(now, limit)` removes the rows whose time has come. The months sweep removes them too once their month is old enough. An implementer of `UsageLedger` outside this workspace adds both.
`MemoryStore` now clears the thread of an erased thread's rows, as the SQL stores do.
Three conformance cases hold every store to it: `a_row_is_counted_on_a_day_and_has_a_kind`, `a_breakdown_cuts_the_month_four_ways_and_each_cut_adds_up_to_the_month` and `a_breakdown_stops_at_its_limit_and_says_there_is_more`.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Features
- Notes
- Tests

**`SendRequest.identity` (ADR 0064, slice 2; additive).** `Option<IdentityGrant>`: who the person is, for an agent that lists `identity/v1`. The dispatcher sets it for a message of the person's thread; the verifier and a child session's start leave it `None`. A `SendRequest { .. }` literal outside this workspace needs `identity: None`. `SendCall.identity` of the in-memory agent records it.

## A person's own cloud agents (ADR 0131)

`CloudAgents` is the platform's side: `create`, `list`, `update` and `delete` for one owner, never another. The platform keeps the running agent and counts the agents; a create carries the limit when the deployment has one. `update(owner, account, id, form)` changes an agent, keeps its id and refuses another kind (`Invalid`). `CloudAgentStore` is the orchestrator's own row of each agent (`insert`, `update`, `list`, `delete`). It also holds the lock of one person's writes. `lock(owner, wait)` answers a guard that frees the lock when dropped, or `Busy` past `wait` (30 s, `CLOUD_AGENT_LOCK_WAIT`). `TierSource` says which tier a person is on; `StampTier` reads the edge's stamp. The memory adapters are `MemoryCloudAgents`, `MemoryCloudAgentStore` and `FixedTier`. The testkits are `cloud_agents_conformance!` and `cloud_agent_store_conformance!`. `PgCloudAgents` (`orch-store-postgres`) and `SqliteStore` (`orch-store-sqlite`) implement the store and run its testkit.
