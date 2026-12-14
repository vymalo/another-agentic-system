# orch-core

The pure core of the orchestrator: the contract types of the chat API, the job
ledger and the verification gate, and the one function that decides what happens
next, `transition`. No async, no I/O, no protocol dependencies.

## Where it sits

The innermost crate. Dependency direction: `core` <- `ports` <- `app` <- `api`
([workspace overview](https://github.com/vymalo/another-agentic-system/blob/fc78f5e9/orchestrator/README.md#crates)). Nothing here talks to a store, an agent or the network. So the compiler enforces that the core stays pure
([ADR 0001](../../../docs/architecture/09-architecture-decisions.md),
[ADR 0004](../../../docs/architecture/09-architecture-decisions.md):
protocols are closed enums). The JSON shapes match
[`orchestrator/schema`](../../schema); the design is in
[`docs/orchestrator.md`](../../../docs/orchestrator.md).

`SignedPrompt { envelope, binding }` is the person's envelope with its binding, one value from intake to the agent's request.
`Job::signed_prompt` keeps the one of the thread's latest message (each message replaces it, an unsigned one with nothing)
for the sends the orchestrator starts itself; the thread export leaves it out.

**An agent's input modes (ADR 0128, additive).** `AgentInfo.input_modes` is `Some(types)` only when the live card lists
`file-refs/v1` (`inputModes` on the wire, left out otherwise). A struct literal outside this workspace needs
`input_modes: None`.

**Message parts (ADR 0128, additive).** `MessagePart` is a closed enum: `Data { media_type, data }` and
`File { sha256, size, media_type, filename? }` (`kind`-tagged, camelCase). `check_parts(&[MessagePart])` is pure. It holds
the owner's limits: `MAX_PARTS` 16, `MAX_FILE_PARTS` 10, `MAX_DATA_PART_BYTES` 8 KiB and `MAX_DATA_BYTES` 32 KiB.
`MAX_FILE_BYTES` is 10 MiB, an image too, and `MAX_FILES_BYTES` is 100 MiB. A refusal is a `PartsRefusal`, closed, every
variant `ErrorClass::Invalid`. It reads no store: the application checks that a file exists and that its bytes match its type.
An empty `UserMessageData.parts` is left out of the log, so an old log reads as none. `Input::UserMessage`,
`Command::Delegate`, `Command::Steer` and `Input::Redeliver` take `parts`, so a redelivered message keeps them. A rework, a Stop & send and an edit carry none. The core
refuses a message with parts sent while a stop is pending (`TransitionError::PartsWhileStopping`, class `Rejected`).
`file_refs` also returns the files of `user_message` parts, so a fork copies them. The text stays the person's words only. A
struct literal outside this workspace needs `parts: Vec::new()`.

`RetentionClass` is the six classes of data the retention sweeps remove, the label of `retention_removed_total` (ADR 0094).

## Features and environment

None. (`regex` is a dependency for the redaction filter: pure, no I/O.)

## See also

[`orch-ports`](../ports/README.md), [`orch-app`](../app/README.md).

**`Job.route: Option<AgentId>` (ANR-1061, additive):** the agent a thread's messages are sent to when it is not the agent the thread is aimed at, the person's own agent recorded when the thread's first message provisioned it ([ADR 0103](../../../docs/architecture/09-architecture-decisions.md)); `None` is the thread's own agent. Belongs to the conversation (`Job::next` keeps it), `skip_serializing_if` none, so a ledger without it reads as none and nothing migrates. No event or input is new: the application writes it with the thread's first commit, and `transition` is unchanged. A `Job { .. }` literal outside this workspace needs `route: None`.

**The client the edge stamped (ADR 0119, additive).** `EdgeClient` holds a closed `ClientKind` and a `DeviceId`. The kinds
are `phone`, `desktop`, `web` and `agent`. The device is personal data, and its `Debug` hides it. `Input::UserMessage` and
`Input::StopAndSend` take `edge`. `transition` writes its kind on the `user_message` (`clientKind`). It keeps kind and
device in the job ledger: `Job.edge_client` for the job, `Job.thread_edge_client` for the thread, and
`Job.after_stop_edge_client` for a held text. `Job::next` keeps the thread's. `record_usage` writes the job's kind on the
usage events (`client_kind`). `usage_change`, `UsageRow` and `UsageMonthTotals::clients` carry it to the ledger.
`price_month` copies the split into `PricedMonth::clients`. Serde skips every member when it is none and reads it leniently,
so an older log or ledger reads as none and nothing migrates. A struct literal outside this workspace needs the new member:
`edge: None`, `client_kind: None`, `client: None` or `clients: Vec::new()`.

**`UsageDay`, `UsageKind` and `UsageBreakdown` (ADR 0065, amended 2026-12-11, additive):** a `UsageRow` and a `UsageChange` gain `day` and `kind`. `day` is the UTC day of the
latest event that changed the row. `kind` is a closed set (`UsageKind`): `agent`, `sub_agent`, `asked_agent`, `title`, `description`, `embedding`, `memory_refinement`, `speech`.
`usage_change` gives `asked_agent` to an event whose `path` starts with `ask-`. It gives the kind a small job's total names (`ModelUsageTotalData.kind`, `UsageKind::is_small_job`) to that event. It gives `agent` to every other. Nothing writes `sub_agent`, `embedding`, `memory_refinement` or `speech` yet.
`UsageBreakdown::of(month, by, rows, limit)` cuts a month's rows by `UsageBy` (`day`, `kind`, `conversation`, `agent`) into `UsageGroup`s.
The groups of any cut add up to `UsageMonthTotals::of` over the same rows. A struct literal of `UsageRow` or `UsageChange` outside this workspace needs the two new members.
The tests are `tests/usage_breakdown.rs`.

**Schedules (issue #414, additive).** `schedule` holds the pure rules of a person's schedules. `Timetable` is a

**File refs.** `KnownExtension::FileRefs` (`FILE_REFS_EXTENSION`, `file-refs/v1`): a card that lists it takes a person's files by id. `KnownExtension::ALL` now holds ten.

**Agent-kept schedules.** `ScheduleSource::Agent`, `Schedule::remote`, `KnownExtension::Schedules` (`SCHEDULES_EXTENSION`), two `ScheduleRefusal` values and `Input::ScheduleFired` (a closed enum: new in every `match` on `Input`). It appends the person's prompt and the agent's answer. It starts no job.
five-field cron expression in UTC or an IANA zone, or one `at` instant. `Timetable::next_due(after)`, `due` and `until`
take the instant, so nothing reads a clock.

`ScheduleSource` is closed (`orchestrator` today). `ScheduleRefusal` has a `code()` and the request field it is `at()`.
A firing that comes late fires once and arms the first due time after `now`: missed slots are not replayed. The cron
parser is ours, with property tests, so no dependency is added.
`Origin::Schedule` marks a `user_message` that a schedule sent.

## Cloud agents (`cloud_agent`)

A person's own cloud agents (ADR 0131). `CloudAgentForm` is what a person fills: the kind, a title, a one-line description,
instructions, a model id and tool server ids. `check_form` checks it against a `CloudAgentOffer` and returns every
`FormIssue` at once, each a field and a closed `FormRule`. `CloudAgentId` is `k-<owner>-<6 random>`, 33 characters.
`CloudAgentState` and `CloudAgentErrorCode` are closed; each code has its wire spelling and its class. `TierLimits` maps a
`Tier` to a limit and gives an unknown tier, or none, the `unknown` limit. Nothing here names a tier or a number.

## Questions (`questions/v1`)

The set and the answer are the types of the crate `adam-questions` (adam-rs v0.25.0). It is pure, so this crate may
name it. `QuestionsAskedData::from_value` reads a set and checks it with the crate. It refuses a set that breaks a
rule, whole, and drops an `explore` from every option. `AgentUpdate::QuestionsAsked` becomes the `questions_asked`
event; an A2A agent and the embedded engine send the same update. An answer in the parts of a message to a blocked
thread becomes `questions_answered` in the same commit. It comes before the `user_message`, which keeps the files and
not the answer's data part. `AnswerOutcome` has three values: answered, skipped, investigate. `text_set` is the one
required `text` question that stands for an `input_required` with no set.
`answer_text` is the words that go beside the answer's data part. The checks that need the thread's files are the
application's (`validate_answers_with`). `check_parts` holds the answer's data part to 16 KiB, not 8.

## Team events (ADR 0074)

A team thread's log has ten kinds: `team_formed`, `team_member_added`, `team_member_removed`, `turn_started`, `turn_finished`,
`handoff_proposed`, `handoff_decided`, `fan_in`, `team_capped` and `team_checkpoint`. `TeamEvent::into_body` and
`TeamEvent::from_body` map between the ledger's event and the log's body. The payload types (`TeamFormedData` and nine more)
hold the variant's fields, and a test holds each payload to its variant's JSON without the tag. `TeamLedger::replay_log` rebuilds a
ledger from a thread's events, and skips every other kind. It reads neither the preset's settings nor a person's message: `replay_for_writing` does (see below).

`TeamLedger::decide(proposal, decision)` is what the log gains when **the person** answers the hand-off that waits. That is a `handoff_decided` and, when a redirect goes over the cap, a `team_capped`. It changes nothing: the events are what changes the ledger. It refuses a number that is not the waiting one (`DecideRefusal::Stale`) and nothing waiting. It refuses `auto` and `expired`, which a timer writes, a blank or over-long edit and a bad redirect. `Input::TeamDecided` appends the events in any thread state. `handoff_proposed` carries its `proposal` number, the member's `note` and the timers' seconds (`TeamLedger::proposed_body`).

**The writer (amended 2026-12-13).** `TeamLedger::end_turn(TurnEnd)` takes the end of a member's turn. It answers a `WrittenTurn`: the events to append in order and the command the fold asked for. It also says what became of the hand-off (`HandoffFate`) and whether one waits. A turn in a fan-out writes its `result` and `handoff` in `turn_finished` and proposes nothing. Another completed turn that hands off writes `handoff_proposed` (and, under `auto`, `handoff_decided`); over the cap it writes `team_capped`. A turn that does not run is `TurnRefusal::NotRunning`. `TeamLedger::replay_for_writing` rebuilds the ledger from the log: `team_formed` may carry `maxHandoffs` and `handoffApproval`, and each `user_message` is `person_spoke` (count to zero, nothing waits). `routed_note` is the note a hand-off goes with (the person's edit, else the member's), and `member_results` the results a fan-in member is given. `Input::TeamTurnEnded` appends the events in any state and blocks a queued or working thread when a hand-off waits. It also arms `Timer::HandoffAuto` and `Timer::HandoffExpiry` from the `handoff_proposed` it appends, and none under `auto`. `Input::TeamTimed` appends the `handoff_decided` that `TeamLedger::due` gave a timer, as the system. No type holds a tier. `tests/team_writer.rs` and `tests/team_timers.rs` hold it.

**Routing (amended 2026-12-13).** `TeamLedger::decide_and_route` and `due_and_route` add a `turn_started` for each member a sent-on hand-off goes to. The writer does so under `auto`, and writes `fan_in` for the last fanned-out member. `Input::TeamDecided` and `TeamTimed` move a thread that the hand-off blocked to `working`. `routed_turns` folds the log into the turns a route started and not ended, each a `RoutedTask` with its note or fan-in results. A decision with no hand-off waiting routes nothing. `tests/team_routing.rs` holds it, with a property that a proposal routes at most once.

**Checkpoints (amended 2026-12-13).** `team_checkpoint` holds a `checkpoint` number, and in the person's answer a `decision` (`TeamEvent::CheckpointDecided`). `end_turn` writes one for a completed turn outside a fan-out. The turn asks by its last `[checkpoint: …]` line or by the preset's "pause after" (`team_formed.checkpoints`), unless the `checkpoint` tool wrote it first (`TeamLedger::ask_checkpoint`). A checkpoint wins over a hand-off of the same turn (`HandoffFate::PausedByCheckpoint`): no proposal. `decide_checkpoint` is the person's answer. `Input::TeamCheckpointAsked` appends the tool's event, and `Input::TeamDecided` moves a thread the checkpoint blocked to `done`. `tests/team_checkpoint.rs` holds it.

## The team push (ADR 0074, slice T1c)

`build_team_push` builds the text a member is told at the start of its turn. It is pure: no store, no model, no clock. Its `PushInput`
holds the member, its `MemberHistory`, a `PushCursor` (`delivered_through` and `briefed`), the brief, the `PushEntry` values, the
`TeamLedger` and a `PushBudget`. It returns a `TeamPush`: the text, its estimated tokens, the cursor to keep once the turn is
accepted, and what it shortened or left out.

An agent that keeps its history gets only entries after the cursor, none of its own. `orchestrator-sends` gets the history each
turn. The core writes each label from the author and the kind. Every line of an entry after its first gets two spaces of indent, as
in a fork's history. Other line breaks become newlines first.

The budget is never exceeded. Over it come the notes and results whole, the 8 newest whole, and one 400-character line for each
older entry, with a pointer to `read_thread`. If that is still over, the oldest go. `PushBudget::halved` gives the one retry at
half the budget. The live state ends the push, at most 1 KiB (`team_live_state`). `estimate_push_tokens` counts a quarter of the
UTF-8 bytes, rounded up. That is `chars / 4` for ASCII and never lower elsewhere.

`read_thread` (T5) has its rules in `src/team/read.rs`. `read_scope` allows a thread or its same-person child. `StepsFold` builds labelled entries. `ReadInclude` is `steps` or `summary`. `page_steps` cuts pages; `window_start` reads a long thread from its newest end. `summary_range`, `summary_prompt` and `SummaryCache` are the summary's rules. `TeamSummaryData` is the `team_summary` event (`tests/team_read.rs`).

## Tool approvals (`approvals/v1`, experimental)

A tool call can wait for the person's yes (ADR 0135). `ToolApprovalAsked` is the ask: the call's id, the tool, the question
and the arguments. `ToolApprovalAnswered` is the decision and who gave it. The decision is `Allow`, or `Refuse` with an optional
reason. `ToolApprovalBy::Person` is the person, and `Mode(name)` is the permission mode that answered for them. Both refuse
a value over a bound, whole, as `QuestionsAskedData::from_value` does. `AgentUpdate::ToolApprovalAsked` becomes the `tool_approval_asked`
event and opens `Job::approval`, the ledger of the call the job waits on and the last one answered. `Input::Approval` is the
person's decision, by the call's id. It is valid while that call waits and the thread is `blocked`, **once**: the loser gets
`TransitionError::ApprovalNotOpen`, naming who answered. It is never valid on a helper session's thread. It logs
`tool_approval_answered` with `by: person` and orders `Command::DelegateApproval`. While a call waits, a message and a Stop & send are refused
(`ApprovalPending`): text is never read as the answer. The answer, a stop, a failed delivery, a status that is not the
pause and the end of the task close the ledger. The embedded engine produces the ask; the A2A half is not built.

## The full description

The owner keeps the full text of this page in a private context repository.
These sections of it are not on this page:

- API at a glance
- Tests

**Identity (ADR 0064, slice 2; additive).** `identity` holds the part of `identity/v1` that is not a secret. `IdentityGrant` names the thread, job, agent, caller (`main` or `ask:n`), depth and owner, and may carry the person's GitHub link (`LinkClaim`). Its `Debug` hides the owner and the link. `IdentityPolicy` says which agent may be told which claim (`IdentityClaim`, closed). An agent it does not name is told the pseudonym only. `IDENTITY_EXTENSION` is the URI.

**Small jobs in the usage ledger (ADR 0065, amended 2026-12-12, additive).** `Input::UtilityUsage { kind, task, totals }` belongs to the dispatcher alone: a person never submits it. In every state it logs one `model_usage_total` of the agent `orchestrator` (`SMALL_JOB_AGENT`) with `ModelUsageTotalData.kind` set. The job is then a row of its own of that kind in the usage of the thread's owner. It moves no state. The input logs nothing when the kind is not a small job, or the id or counts fail the door. `ModelUsageTotalData` gains `kind: Option<UsageKind>`. Only a small job writes it, and it is omitted otherwise. It reads leniently: a word this build does not know is none. `TokenCounts::saturating_add` sums the calls of one job. A struct literal of `ModelUsageTotalData` outside this workspace needs `kind: None`; a `match` on `Input` needs the new variant. The tests are `tests/usage_small_jobs.rs`.

## Importing a conversation

[The import page](import.md) has it.
