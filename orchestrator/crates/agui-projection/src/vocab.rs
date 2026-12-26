//! The `vymalo.*` vocabulary of `docs/api/agui.md`: activity types, metadata keys, error codes.

use orch_agui_proto::Metadata;
use orch_core::{
    Actor, AgentStatus, AnswerVia, MessagePart, MessagePurpose, QuestionsSet, ThreadId, Timestamp,
    UserMessageData,
};
use serde_json::{Value, json};

/// The member of every `vymalo.*` activity's content that says when its event happened (the
/// event's `at`, RFC 3339).
pub const AT_KEY: &str = "at";

/// Activity type of a status line (`{status, detail?, at}`). The words of a `completed`,
/// `input_required` or `auth_required` status are an assistant message (`st-<seq>`) instead of
/// its `detail`.
pub const ACTIVITY_STATUS: &str = "vymalo.status";
/// Activity type of an artifact (`{kind, name, mimeType?, uri?, text?, at}` plus the fields of its
/// kind: `branch` `{repository, branch, sha, shortSha}`, `checks` `{passed, sha, shortSha}`,
/// `pull_request` `{url, number?, repository?, branch?}`, `file` nothing more).
pub const ACTIVITY_ARTIFACT: &str = "vymalo.artifact";
/// Activity type of an error (`{message, retryable, at}`).
pub const ACTIVITY_ERROR: &str = "vymalo.error";

/// Activity type of an A2UI surface: the ecosystem's, not ours (`@ag-ui/a2ui-middleware`,
/// *verified 2026-09-29*). Its content is `{a2ui_operations: [A2UI message]}`.
pub const ACTIVITY_A2UI_SURFACE: &str = "a2ui-surface";
/// The member of an `a2ui-surface` activity's content that holds the operations.
pub const A2UI_OPERATIONS_KEY: &str = "a2ui_operations";
/// Activity type of a verification source's answer (`vymalo.check`, ADR 0018): the content is the
/// `check_result` event's data, `{source, attempt, status, name?, commit?, summary?, stale?,
/// findings?}`, plus `at`.
pub const ACTIVITY_CHECK: &str = "vymalo.check";
/// Activity type of a CI report (`vymalo.ci`, ADR 0017): the content is
/// `{name, conclusion, passed, sha, shortSha, provider, repository, branch?, url?, summary?, at}`; `summary`
/// (and `name`, `branch`) come from outside and are untrusted text.
pub const ACTIVITY_CI: &str = "vymalo.ci";
/// Activity type of a rework (`vymalo.rework`, ADR 0018): the content is the `rework` event's
/// data, `{attempt, maxAttempts, findings: [{source, findings}]}`, plus `at`.
pub const ACTIVITY_REWORK: &str = "vymalo.rework";
/// Activity type of the start of a thread's next job (`vymalo.job`, ADR 0020): the content is
/// `{job, round?, at}`, the number of the job that started (from 2; 1 for a child thread's first
/// round) and, for a job that follows a round of a child session (ADR 0072), `round: {number, by?}`;
/// its id is `job-<job>`.
pub const ACTIVITY_JOB: &str = "vymalo.job";
/// Activity type of the start of a fork (`vymalo.fork`, ADR 0029): the content is `{from: {threadId,
/// seq}, kind, title, target: {agentId, release?}, at}`, and its id is `fork-<seq>` of the
/// `thread_forked` event. A thread that began as a copy of another says so once, where the copy
/// ends. `title` is the parent's, as it was when the fork was made.
pub const ACTIVITY_FORK: &str = "vymalo.fork";
/// Activity type of a change of the MCP servers attached to the thread (`vymalo.tools`, ADR 0024):
/// the content is `{attached?: [id], detached?: [id], at}`, the server ids that came or went, and
/// its id is `evt-<seq>` of the `tools_attached` or `tools_detached` event. Ids only: no URL, no
/// credential.
pub const ACTIVITY_TOOLS: &str = "vymalo.tools";
/// Activity type of the suggestions offered under a job's finished answer (`vymalo.suggestions`,
/// ADR 0035, amended 2026-11-28): the content is `{job, suggestions: [string], at}`, at most three
/// suggestions of at most 80 characters each, and its id is `suggestions-<job>`. They fill the
/// message box and never send (ADR 0013, rule 7).
pub const ACTIVITY_SUGGESTIONS: &str = "vymalo.suggestions";
/// Activity type of a user's action on a surface (`{surfaceId, name, sourceComponentId, context, at}`).
pub const ACTIVITY_ACTION: &str = "vymalo.action";

/// Activity type of a step of the agent's work (`vymalo.step`, ADR 0025): the content is `{id,
/// path, kind, label, state, icon?, detail?, startedAt, at}`; its id is `step-<seq of the step's
/// first event>`, and every event of the step says it again with `replace`. `label` and `detail`
/// come from an agent and are untrusted text.
pub const ACTIVITY_STEP: &str = "vymalo.step";

/// Activity type of an agent the thread's agent asked (`vymalo.ask`, ADR 0026): its id is
/// `ask-<n>`, the ask's step, and it says the ask again with `replace` when it ends. The content is
/// `{ask, agent, by, depth, text, stepId, parentStepId?, state, startedAt, at}` and, once the ask
/// ended, what it ended with: `answer?` (the asked agent's last words), `question?` (what it asks
/// back), `artifacts?` (`[{name, uri?, mimeType?}]`) and `error?`. `state` is `running` or the
/// outcome (`completed`, `input_required`, `auth_required`, `failed`, `rejected`, `canceled`,
/// `timed_out`). `text`, `answer`, `question` and `error` come from agents and are untrusted text.
pub const ACTIVITY_ASK: &str = "vymalo.ask";

/// Activity type of a child session (`vymalo.session`, ADR 0072): its id is `session-<seq>`, the
/// seq of the `child_session_opened`, and every later event of the session says it again with
/// `replace`. The content is `{session, threadId, agent, description, keepOpen, state, round?,
/// report?, at}`: `state` is `working` while a round runs or waits for the person (a `blocked`
/// report), `idle` when a round ended and none runs (also a session opened with no round), and
/// `closed` once the session was; `round` is the newest round the log names and `report` how it
/// ended (`done`, `failed`, `canceled`, `blocked`). `agent` and `description` are an agent's words
/// (untrusted text).
pub const ACTIVITY_SESSION: &str = "vymalo.session";

/// Activity type of a start a person asked for (`vymalo.sessionStart`, ADR 0072, S3): its id is
/// `session-start-<request>` and it says the start again with `replace` when it ended. The content
/// is `{request, agent, description, keepOpen, state, threadId?, session?, reason?, at}`: `state` is
/// `starting`, `opened` (with `threadId` and `session`) or `failed` (with `reason`, the agent's
/// words, untrusted text). It holds no prompt: that is the child thread's first message.
pub const ACTIVITY_SESSION_START: &str = "vymalo.sessionStart";

/// Activity type of a trusted component an agent asked the client to draw (`vymalo.trustedRequest`,
/// ADR 0083): its id is `trusted-<seq>` of the `trusted_request` event, and it does not `replace`.
/// The content is `{component, hints, at}`: `component` is one this build draws (`McpCredential`),
/// and `hints` is `{name?, scopes?, expiresInDays?}`, the agent's bounded suggestions (untrusted
/// text) that the person edits before anything is granted. The client draws the interface and its
/// frame; the agent never does.
pub const ACTIVITY_TRUSTED_REQUEST: &str = "vymalo.trustedRequest";

/// Activity type of a team thread's members (`vymalo.team`, ADR 0074, slice T8b). Its id is `team`
/// and it `replace`s: the thread's latest list. It is said when the team is formed and each time a
/// member joins or leaves. The content is `{lead?, members: [{name, agent, role}], at}`. `name` and
/// `lead` are member names the core checked and `agent` an agent id; `role` is the preset's text,
/// at most 280 characters, and **untrusted**: a client shows it as plain text. A client labels a
/// message by [`MEMBER_KEY`] and offers these names in a redirect.
pub const ACTIVITY_TEAM: &str = "vymalo.team";

/// Activity type of a hand-off that waits for the person, or was answered (`vymalo.handoff`, ADR 0074
/// decision 10, amended 2026-12-12). Its id is `handoff-<n>` for the hand-off numbered `n`, and it
/// `replace`s: the same card says `state: "pending"` and later how it ended. The content is
/// `{proposal, from, to, note?, state, autoAfter?, expiresAfter?, used?, decision?, at}`. `used` is the
/// hand-offs the person's last message has used, this one included (the ledger's count; absent in a log
/// written before it): a card says "uses 1 of 6" with it. `from` and every name
/// in `to` are member names the core checked; `note` is the proposing member's text, bounded to 8 KiB,
/// and **untrusted**: a client shows it as plain text and never as markup, a link or an action. The
/// answer is the procedure `decideHandoff`, not a `resume`.
pub const ACTIVITY_HANDOFF: &str = "vymalo.handoff";

/// Activity type of a thread of comments (`vymalo.comment`, `docs/api/comments.md`). Its id is `comment-<root>`
/// for the thread of comments the comment `<root>` opened, and it `replace`s: the latest word on it. The content is
/// `{rootId, commentId, change, messageId, replies, resolved, at}`; `change` is `created`, `resolved`, `reopened`
/// or `deleted`, and a deletion of the root says `replies: 0`. **It carries no text**: a client reads the comments
/// again (`listComments`), so a comment deleted for good is not kept in the log. The actor of the frame is who
/// changed it (a person, or an agent the thread runs).
pub const ACTIVITY_COMMENT: &str = "vymalo.comment";

/// Activity type of a note about the person that the thread's agent saved or forgot (`vymalo.memory`, ADR 0091,
/// `docs/api/memory-v1.md`). Its id is `memory-<noteId>` and it `replace`s: the latest word on that note. The content
/// is `{noteId, change, at}`; `change` is `saved` or `forgotten`. **It carries no words**: a client reads the person's
/// notes (`listMyMemories`), so a note deleted for good is not kept in the log. The actor of the frame is the agent.
pub const ACTIVITY_MEMORY: &str = "vymalo.memory";

/// Activity type of what a person's line in a shared project suggests (`vymalo.project-proposal`, ADR 0139,
/// `docs/api/shared-projects-v1/chats.md`). Its id is `project-proposal-<id>`, and it `replace`s: the same card is
/// `open`, then `sent` or `closed`. The content is the contract's `ProjectProposal`, whole, and `at`. The titles of its
/// places and each `why` are **untrusted**: a client shows them as plain text. The line sent nothing: the person's device
/// signs the words for the chat they pick.
pub const ACTIVITY_PROJECT_PROPOSAL: &str = "vymalo.project-proposal";

/// The reason of the interrupt a pending hand-off makes (`RUN_FINISHED`, `outcome.type: "interrupt"`):
/// the interrupt has no `responseSchema` and no questions. Its `message` is the core's own words, with
/// member names only and never the note.
pub const INTERRUPT_HANDOFF: &str = "handoff";

/// Activity type of a checkpoint that waits for the person, or was answered (`vymalo.checkpoint`, ADR
/// 0074 decision 11, amended 2026-12-13). Its id is `checkpoint-<n>` for the checkpoint numbered `n`, and
/// it `replace`s: the same card says `state: "pending"` and later `continued` or `superseded`. The
/// content is `{checkpoint, member, reason, state, decision?, at}`. `member` is a member name the core
/// checked; `reason` is the member's text, at most 512 bytes, and **untrusted**: a client shows it as
/// plain text and never as markup, a link or an action. The answer is the procedure
/// `decideCheckpoint`, not a `resume`.
pub const ACTIVITY_CHECKPOINT: &str = "vymalo.checkpoint";

/// Activity type of a run a limit held (`vymalo.limit`, `docs/api/limits.md`): `deferred` to the turn of a
/// window, or `stopped` mid-run. Its id is `limit-<seq>` and it does not `replace`. The content is
/// `{action, code, limit, inUse, max, until?, message, at}`: `code` is the problem code a refusal of the same
/// limit has (`over_limit`, `allowance_spent`) or `safety_stop`, `until` the start time of a deferred run or the turn of the
/// window of a stopped one, `message` the words for the person.
pub const ACTIVITY_LIMIT: &str = "vymalo.limit";

/// `RUN_ERROR.code` of a run a limit stopped mid-run, for a rule with `pause` (or `queue`): as the problem code.
pub const CODE_OVER_LIMIT: &str = "over_limit";
/// `RUN_ERROR.code` of a run stopped mid-run for the token allowance of a rule with `refuse`.
pub const CODE_ALLOWANCE_SPENT: &str = "allowance_spent";
/// `RUN_ERROR.code` of a run that a safety check of the agent's host stopped (`docs/api/safety-stops.md`).
pub const CODE_SAFETY_STOP: &str = "safety_stop";

/// The reason of the interrupt a pending checkpoint makes (`RUN_FINISHED`, `outcome.type: "interrupt"`):
/// the interrupt has no `responseSchema` and no questions. Its `message` is the core's own words, with
/// the member's name only and never the reason.
pub const INTERRUPT_CHECKPOINT: &str = "checkpoint";

/// Metadata member of a session's `SUBAGENT_STARTED`: the id of the child thread that holds its log.
pub const CHILD_THREAD_KEY: &str = "vymalo.childThread";

/// Metadata member of a session's `SUBAGENT_STARTED`: the session's id, the agent's own.
pub const SESSION_KEY: &str = "vymalo.session";

/// `CUSTOM` name of a tool call that waits for the person's yes (`vymalo.approval`, `approvals/v1`,
/// ADR 0135): the value is the `tool_approval_asked` event's data (`{callId, tool, question,
/// arguments?, argumentsCut}`) plus `at`. One event for one ask, said inside a run, in the agent's
/// invocation. Every text of it is the agent's (untrusted text), and `argumentsCut: true` says the
/// arguments are not what runs: a client then disables Allow or says so.
pub const CUSTOM_APPROVAL: &str = "vymalo.approval";
/// `CUSTOM` name of the decision on such a call (`vymalo.approvalAnswered`, ADR 0135): the value is
/// the `tool_approval_answered` event's data (`{callId, decision, by}`) plus `at`. It is what takes
/// the card away on a device that did not press.
pub const CUSTOM_APPROVAL_ANSWERED: &str = "vymalo.approvalAnswered";
/// `CUSTOM` name of the tokens of one model call (`vymalo.usage`, ADR 0056): the value is the
/// `model_usage` event's data (`{job, agent, task, call, path, provider?, model, inputTokens,
/// outputTokens, totalTokens, reasoningTokens?, cachedInputTokens?, cacheWriteInputTokens?,
/// contextWindow?, billingId?, responseId?}`) plus `by` (`{kind: "agent" | "subagent" | "ask", name}`: who spent them) and
/// `at`. Attributed to the subagent the path names while it is open, else to the agent's invocation.
/// Labels and numbers only.
pub const CUSTOM_USAGE: &str = "vymalo.usage";
/// `CUSTOM` name of a task's token totals (`vymalo.usage_total`, ADR 0056): the value is the
/// `model_usage_total` event's data (`{job, agent, task, path?, totals: [TokenUsage]}`) plus `by` and
/// `at`, attributed like [`CUSTOM_USAGE`]: an asked agent's are said under its `sub-ask-<n>`.
pub const CUSTOM_USAGE_TOTAL: &str = "vymalo.usage_total";

/// Metadata key naming who produced an event (`{type, name, revision?}`).
pub const ACTOR_KEY: &str = "vymalo.actor";
/// Metadata key naming the team member that spoke (`vymalo.member`, ADR 0074, slice T8b): a member
/// name the core checked, on the `SUBAGENT_STARTED` of a turn and on the `TEXT_MESSAGE_START` of the
/// agent's words. Present only on a team thread and only when the log says which member it was (an
/// agent that runs one member, or the one of its members whose turn runs); absent otherwise, and
/// absent for a reader of a shared thread, who never sees the team's log.
pub const MEMBER_KEY: &str = "vymalo.member";
/// Metadata key of the time of an event that opens something a reader dates: the person's
/// `TEXT_MESSAGE_START` and an invocation's `SUBAGENT_STARTED` (RFC 3339, the log event's `at`). The
/// runtime stamps a message with the time it arrived in the browser, which for a log that is read again
/// (a reload, a shared link) is now; this is when it happened. Absent on every other event.
pub const WHEN_KEY: &str = "vymalo.at";
/// Metadata key of a `RUN_ERROR` carrying the problem (`{type, title, detail?}`).
pub const PROBLEM_KEY: &str = "vymalo.problem";
/// Metadata key of live text (ADR 0027): on the `TEXT_MESSAGE_START` that opens a live message
/// (`{}`), on its `CONTENT` (`{offset}`: the UTF-16 code units already sent before the delta), on
/// the `CONTENT` and `END` of the log's final message that completes it (`{offset, final: true}`
/// and `{final: true}`), and on the `END` of a live message that was given up (`{abandoned: true}`).
pub const LIVE_KEY: &str = "vymalo.live";

/// Metadata key of what an agent's words are for (ADR 0031): `"working"` or `"answer"`, on the
/// `TEXT_MESSAGE_START` of an agent message whose `agent_message` says. Absent when it does not
/// (a plain A2A `Message`, and every log written before the field existed).
pub const PURPOSE_KEY: &str = "vymalo.purpose";
/// Metadata key of how an answer was announced (ADR 0031): `"turn_output"`, on the same `START`,
/// beside `vymalo.purpose` `"answer"`. Reserved: nothing writes it yet.
pub const VIA_KEY: &str = "vymalo.via";
/// Metadata key of a reply the agent was stopped in: `true` on the `TEXT_MESSAGE_START` of an
/// `agent_message` marked `stopped` (and `stopped: true` in [`LIVE_KEY`] on the `END` that completes
/// a live message). Absent otherwise.
pub const STOPPED_KEY: &str = "vymalo.stopped";

/// The `forwardedProps` key that says how a message sent while a run is open is delivered (ADR
/// 0036): `"steer"` or `"interrupt"`. Without it such a run is refused (409).
pub const SEND_KEY: &str = "vymalo.send";

/// Metadata key of how a message reached an agent that was working (ADR 0036): `"steer"` or
/// `"interrupt"`, or `"wait"` in a chat of a shared project (ADR 0139), on the `TEXT_MESSAGE_START`
/// of a user message the core logged with that `delivery`. Absent on every other message (and on every log written before the field existed).
pub const DELIVERY_KEY: &str = "vymalo.delivery";

/// Metadata key of a person of a shared project (ADR 0139), by their id in it: on the
/// `TEXT_MESSAGE_START` of a message, who wrote it; on a `RUN_STARTED`, whom the run works for. Only in
/// a chat of a project.
pub const PERSON_KEY: &str = "vymalo.person";

/// The `CUSTOM` event that says what became of a message that waited in a chat of a shared project
/// (ADR 0139): `{messageId, person, outcome, at}`, `outcome` one of `started`, `expired`, `left`.
pub const CUSTOM_WAITING: &str = "vymalo.waiting";

/// Metadata key of the agents a person mentioned in a message (ADR 0026, `mentions/v1`): the
/// references as the `user_message` stores them, `[{agentId, label, start, end, cardUrl?}]`
/// (offsets are UTF-16 code units into the message text), on the `TEXT_MESSAGE_START` of a user
/// message that has any. Absent when it has none, and in every log written before the field
/// existed.
pub const MENTIONS_KEY: &str = "vymalo.mentions";

/// Metadata key of the typed parts of a person's message (ADR 0128, `message-parts/v1`): on the
/// `TEXT_MESSAGE_START` of a user message that has any, an array of `{kind: "data", mediaType,
/// data}` and `{kind: "file", fileId, size, mediaType, filename?}`, in the order they were sent. A
/// file is named by the id the upload route gave it (`file-<thread>-<sha256>`), never by a link.
/// Absent when the message has none, and in every log written before the field existed. A reader of
/// a shared thread is shown none (`orch_app::reader_event` takes them out of the event).
pub const PARTS_KEY: &str = "vymalo.parts";

/// Metadata key of the access tier a person picked for a message (ADR 0061, `access-tier/v1`): one of
/// `plan`, `edits`, `auto`, `bypass`, as the `user_message` stores it, on the `TEXT_MESSAGE_START` of a
/// user message that named one. Absent when it named none, and in every log written before the
/// field existed.
pub const TIER_KEY: &str = "vymalo.tier";

/// Metadata key of the network tier a message was sent under (ADR 0062, `network-tier/v1`), as
/// [`TIER_KEY`].
pub const NETWORK_TIER_KEY: &str = "vymalo.networkTier";

/// Metadata key of the surface a user message came in through (`Origin`, ADR 0019): `"mcp"` or
/// `"schedule"` (the person's schedule fired it, issue #414), on the `TEXT_MESSAGE_START` of a user
/// message whose origin is not the chat. Absent for the chat (`agui`, the default) and in every log
/// written before the field existed.
pub const ORIGIN_KEY: &str = "vymalo.origin";

/// `"background"` (`MessageKind`): on the `TEXT_MESSAGE_START` of a message nobody typed in the thread, a GitHub
/// delivery, a message from another agent or the result of a background task. A message a person typed has no member:
/// no `vymalo.kind` reads as `user`, as no `vymalo.origin` reads as the chat. A log written before the member existed
/// reads the same way: the kind is derived on read.
pub const KIND_KEY: &str = "vymalo.kind";

/// `"notification"`, `"actor"` or `"task_result"` (`MessageSource`): on the `TEXT_MESSAGE_START` of a `background`
/// message only. No member for a `user` message.
pub const SOURCE_KEY: &str = "vymalo.source";

/// `{repository, number?, event}` (`HookOrigin`): on the `TEXT_MESSAGE_START` of a `notification` message, where the
/// delivery that wrote it came from, so a client can say "GitHub, comment on #12". `repository` is `owner/name`,
/// `number` is the issue or pull request number and is absent when the event has none, `event` is `issue`,
/// `pull_request` or `comment`. It is the origin of this message's delivery, not of the thread's first trigger. There is
/// no body text and no sender here. No member for any other message, and for a notification an old log did not
/// record, unless the message is the first of its GitHub run, which reads the run's own `hook`.
pub const HOOK_KEY: &str = "vymalo.hook";

/// `SUBAGENT_ERROR.code` of a sub-agent step that ended `failed`.
pub const CODE_STEP_FAILED: &str = "step_failed";
/// `SUBAGENT_ERROR.code` of an asked agent that ended `failed` or `rejected`.
pub const CODE_ASK_FAILED: &str = "ask_failed";
/// `SUBAGENT_ERROR.code` of an asked agent that did not answer by its deadline.
pub const CODE_ASK_TIMED_OUT: &str = "ask_timed_out";

/// `RUN_ERROR.code` for an agent that reported `failed` (or `rejected`).
pub const CODE_AGENT_FAILED: &str = "agent_failed";
/// `RUN_ERROR.code` for a delegation that could not be delivered.
pub const CODE_DELIVERY_FAILED: &str = "delivery_failed";
/// `SUBAGENT_ERROR.code` of the verifier's invocation when the verification is held because the
/// verifier could not be used or did not answer in time.
pub const CODE_VERIFIER_FAILED: &str = "verifier_failed";
/// `SUBAGENT_ERROR.code` of a session whose round failed.
pub const CODE_SESSION_FAILED: &str = "session_failed";

/// `RUN_ERROR.code` for a job whose work did not pass the verification gate in its last attempt.
pub const CODE_CHECKS_FAILED: &str = "checks_failed";

/// The release-channels extension URI (ADR 0008): the key of `forwardedProps` that selects a
/// release when a thread is created.
pub const RELEASE_CHANNELS_URI: &str =
    "https://agents.vymalo.com/a2a/extensions/release-channels/v1";

/// `{"vymalo.actor": {type, name, revision?}}`.
pub(crate) fn actor_metadata(actor: &Actor) -> Metadata {
    let mut metadata = Metadata::new();
    // `Actor` is plain strings and an enum: it always serialises.
    metadata.insert(
        ACTOR_KEY.to_owned(),
        serde_json::to_value(actor).unwrap_or(Value::Null),
    );
    metadata
}

/// The metadata of a user message's `TEXT_MESSAGE_START`: who sent it, how it reached the agent
/// when the log says (`vymalo.delivery`), the agents it mentions (`vymalo.mentions`) when it
/// does, the access tier it named (`vymalo.tier`) when it named one, and its origin (`vymalo.origin`) when
/// it is not the chat: no member when it did not.
pub(crate) fn user_message_metadata(
    actor: &Actor,
    message: &UserMessageData,
    at: Timestamp,
    thread: ThreadId,
    seq: i64,
    thread_hook: Option<&orch_core::HookOrigin>,
) -> Metadata {
    let mut metadata = actor_metadata(actor);
    metadata.insert(WHEN_KEY.to_owned(), Value::from(at.to_string()));
    if let Some(delivery) = message.delivery {
        metadata.insert(DELIVERY_KEY.to_owned(), Value::from(delivery.as_str()));
    }
    if !message.mentions.is_empty() {
        metadata.insert(
            MENTIONS_KEY.to_owned(),
            // plain strings and numbers: it always serialises
            serde_json::to_value(&message.mentions).unwrap_or(Value::Null),
        );
    }
    if !message.parts.is_empty() {
        metadata.insert(PARTS_KEY.to_owned(), parts_value(&message.parts, thread));
    }
    if let Some(tier) = message.tier {
        metadata.insert(TIER_KEY.to_owned(), Value::from(tier.as_str()));
    }
    if let Some(tier) = message.network.tier {
        metadata.insert(NETWORK_TIER_KEY.to_owned(), Value::from(tier.as_str()));
    }
    if !message.origin.is_default() {
        metadata.insert(ORIGIN_KEY.to_owned(), Value::from(message.origin.as_str()));
    }
    // A message the log does not mark is derived from its actor (the store read the idempotency key). Like the
    // origin, the default is no member: a message with no `vymalo.kind` is a `user` message.
    if let Some(source) = message.source_of(actor, None) {
        metadata.insert(
            KIND_KEY.to_owned(),
            Value::from(orch_core::MessageKind::Background.as_str()),
        );
        metadata.insert(SOURCE_KEY.to_owned(), Value::from(source.as_str()));
        // Where the delivery came from: what the message recorded, else, for the first message of a GitHub run that
        // was written before the log recorded it, the run's own origin (the one delivery that made the run). Only a
        // sound origin is shown: the names are untrusted input.
        let origin = message.hook.as_deref().or_else(|| {
            (seq == 1 && source == orch_core::MessageSource::Notification)
                .then_some(thread_hook)
                .flatten()
        });
        if let Some(origin) = origin.filter(|o| o.is_sound()) {
            // plain strings, a number and a word: it always serialises
            metadata.insert(
                HOOK_KEY.to_owned(),
                serde_json::to_value(origin).unwrap_or(Value::Null),
            );
        }
    }
    metadata
}

/// The `vymalo.parts` value: each part as a client names it. A file is `file-<thread>-<sha256>`,
/// the id its upload gave it, with the size, the type and the name the log kept.
pub(crate) fn parts_value(parts: &[MessagePart], thread: ThreadId) -> Value {
    Value::Array(
        parts
            .iter()
            .map(|part| match part {
                MessagePart::Data { media_type, data } => {
                    json!({"kind": "data", "mediaType": media_type, "data": data})
                }
                MessagePart::File {
                    sha256,
                    size,
                    media_type,
                    filename,
                } => {
                    let mut file = json!({
                        "kind": "file",
                        "fileId": format!("file-{thread}-{sha256}"),
                        "size": size,
                        "mediaType": media_type,
                    });
                    if let (Some(name), Some(object)) = (filename, file.as_object_mut()) {
                        object.insert("filename".to_owned(), Value::from(name.as_str()));
                    }
                    file
                }
            })
            .collect(),
    )
}

/// The metadata of an agent message's `TEXT_MESSAGE_START`: who said it, and what it is for when
/// the log says (`vymalo.purpose`, `vymalo.via`: no member when it does not).
pub(crate) fn message_metadata(
    actor: &Actor,
    purpose: Option<MessagePurpose>,
    via: Option<AnswerVia>,
) -> Metadata {
    let mut metadata = actor_metadata(actor);
    if let Some(purpose) = purpose {
        metadata.insert(PURPOSE_KEY.to_owned(), Value::from(purpose.as_str()));
    }
    if let Some(via) = via {
        metadata.insert(VIA_KEY.to_owned(), Value::from(via.as_str()));
    }
    metadata
}

/// The `vymalo.status` content.
pub(crate) fn status_content(status: AgentStatus, detail: Option<&str>) -> Metadata {
    let mut content = Metadata::new();
    content.insert(
        "status".to_owned(),
        serde_json::to_value(status).unwrap_or(Value::Null),
    );
    if let Some(detail) = detail {
        content.insert("detail".to_owned(), Value::from(detail));
    }
    content
}

/// `{"vymalo.problem": {type, title, detail?}}`, in the shape of the API's RFC 9457 problems.
pub(crate) fn problem_metadata(title: &str, detail: &str) -> Metadata {
    let mut metadata = Metadata::new();
    metadata.insert(
        PROBLEM_KEY.to_owned(),
        json!({"type": "about:blank", "title": title, "detail": detail}),
    );
    metadata
}

/// The key of the interrupt's metadata that holds the question set (`questions/v1`, ADR 0129).
pub const QUESTIONS_KEY: &str = "vymalo.questions";

/// The key of the interrupt's metadata that holds the set as the agent asked it, with the `code` of
/// its options: only when an option has one, for a client that reads `code`.
pub const QUESTIONS_WITH_CODE_KEY: &str = "vymalo.questionsWithCode";

/// The schema of an interrupt's answer: generated from the set by `adam-questions`, so that a
/// client that validates against it and the orchestrator's checks agree (section 8 of the contract).
pub(crate) fn response_schema(set: &QuestionsSet) -> Metadata {
    match set.response_schema() {
        Value::Object(map) => map,
        _ => Metadata::new(),
    }
}

/// `{"vymalo.questions": <the set>}`: what the interrupt carries for a client to draw.
///
/// Every client reads that key, and one that does not know an option's `code` refuses a set that
/// has it. So that set holds each code in its question's `description`
/// ([`orch_core::without_code`]), and the set as it was asked is beside it under
/// [`QUESTIONS_WITH_CODE_KEY`]. The choice is each client's own: two that read one thread may differ.
pub(crate) fn questions_metadata(set: &QuestionsSet) -> Metadata {
    let value = |set: &QuestionsSet| serde_json::to_value(set).unwrap_or(Value::Null);
    let mut metadata = Metadata::new();
    match orch_core::without_code(set) {
        Some(plain) => {
            metadata.insert(QUESTIONS_KEY.to_owned(), value(&plain));
            metadata.insert(QUESTIONS_WITH_CODE_KEY.to_owned(), value(set));
        }
        None => {
            metadata.insert(QUESTIONS_KEY.to_owned(), value(set));
        }
    }
    metadata
}
