use std::time::Duration;

use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{AppError, AttachmentRefusal, PromptRefusal, TeamPresetRefusal, UserToolRefusal};
use orch_core::{Classify, ErrorClass, ForkError, report};
use orch_ports::ProvisionError;
use serde::Serialize;

/// RFC 9457 problem details (`application/problem+json`), the contract's `Problem` response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// Always `about:blank` (the status says it all).
    #[serde(rename = "type")]
    pub r#type: String,
    /// Short summary.
    pub title: String,
    /// HTTP status.
    pub status: u16,
    /// Human-readable explanation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// A stable, machine-readable name for the problem, where a client acts on one (`turn_open`:
    /// try again when the turn has ended). RFC 9457 allows extension members.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The extension members of the prompt library's problems (ADR 0070), boxed so that every
    /// `Result<_, Problem>` of this crate stays small.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub ext: Option<Box<ProblemExt>>,
}

/// The extension members of a problem (RFC 9457 allows them), boxed beside `Problem::ext`: where a
/// save of the prompt library is refused, or which answer and which rule (`at`, `offset`,
/// `question`, `rule`); which models or levels an agent offers (`offered`); the lowest client
/// version a deployment serves (`minClientVersion`); the limit a person reached and its usage
/// (`limit`, `inUse`, `max`); and why a client should not retry (`reason`, `prompt_signature_invalid`).
/// They name positions, ids, counts and codes, never a word of a prompt, an answer, a credential or
/// a signature.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProblemExt {
    /// Where a save is refused (`createPrompt`, `updatePrompt`): `name`, `body`,
    /// `variables.<i>.<member>`, `audience`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// The UTF-16 offset in the body of the `{{` concerned (`bad_reference`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    /// `invalid_answer` (`renderPrompt`): the id of the variable whose answer is refused, or `*`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// `invalid_answer`: the rule that failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    /// `model_not_offered` and `reasoning_not_offered` (ADR 0086): the aliases or levels the agent's
    /// live card offers, empty when it lists none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offered: Option<Vec<String>>,
    /// `client_update_required`: the lowest application version this deployment serves.
    #[serde(rename = "minClientVersion", skip_serializing_if = "Option::is_none")]
    pub min_client_version: Option<String>,
    /// `over_limit` (ADR 0081): the name of the limit the person reached
    /// (`messages_per_minute`); `cloud_agent_limit` (ADR 0131): its number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<LimitValue>,
    /// `cloud_agent_invalid` (ADR 0131): the form's field that breaks its rule (`title`,
    /// `toolServers[websearch]`); `rule` says which.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// `model_key_refused`: why the provider did not accept the key, `refused` or `unreachable`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// `over_limit`: how much of the limit the person used in its window.
    #[serde(rename = "inUse", skip_serializing_if = "Option::is_none")]
    pub in_use: Option<u64>,
    /// `over_limit`: the value of the limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u64>,
    /// `prompt_signature_invalid` and `prompt_signature_expired` (ADR 0087, decision 7): the reason
    /// the client sees, `invalid` or `expired`. The finer one (`missing`, `malformed`, `mismatch`,
    /// `ahead`) is in the orchestrator's log and never in the response.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// What `limit` of a problem says: the name of a limit of a role, or the number of a limit of cloud
/// agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum LimitValue {
    /// `over_limit`: `messages_per_minute`.
    Name(String),
    /// `cloud_agent_limit`: how many the person may have.
    Count(u32),
}

impl Problem {
    /// A problem with the canonical title of `status`.
    pub fn new(status: StatusCode, detail: impl Into<String>) -> Self {
        Problem {
            r#type: "about:blank".to_owned(),
            title: status.canonical_reason().unwrap_or("Error").to_owned(),
            status: status.as_u16(),
            detail: Some(detail.into()),
            code: None,
            ext: None,
        }
    }

    /// The same problem with a machine-readable `code`.
    #[must_use]
    pub fn with_code(mut self, code: &str) -> Self {
        self.code = Some(code.to_owned());
        self
    }

    /// The same problem with a stable `type` (RFC 9457), where a client matches on it.
    #[must_use]
    pub fn with_type(mut self, uri: &str) -> Self {
        self.r#type = uri.to_owned();
        self
    }

    /// The same problem saying the lowest application version this deployment serves.
    #[must_use]
    pub fn with_min_client_version(mut self, version: &str) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            min_client_version: Some(version.to_owned()),
            ..ProblemExt::default()
        }));
        self
    }

    /// The same problem saying where a save is refused, and for a reference the UTF-16 offset.
    #[must_use]
    pub fn with_place(mut self, at: &str, offset: Option<u32>) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            at: Some(at.to_owned()),
            offset,
            ..ProblemExt::default()
        }));
        self
    }

    /// The same problem saying why the provider did not accept the key (`model_key_refused`).
    #[must_use]
    pub fn with_model_key_class(mut self, class: &str) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            class: Some(class.to_owned()),
            ..ProblemExt::default()
        }));
        self
    }

    /// The same problem saying which field of a form breaks which rule (`cloud_agent_invalid`).
    #[must_use]
    pub fn with_field(mut self, field: &str, rule: &str) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            field: Some(field.to_owned()),
            rule: Some(rule.to_owned()),
            ..ProblemExt::default()
        }));
        self
    }

    /// The same problem naming how many cloud agents the person may have and how many they have
    /// (`cloud_agent_limit`).
    #[must_use]
    pub fn with_cloud_agent_limit(mut self, limit: u32, in_use: u32) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            limit: Some(LimitValue::Count(limit)),
            in_use: Some(u64::from(in_use)),
            ..ProblemExt::default()
        }));
        self
    }

    /// The same problem saying which answer is refused and by which rule.
    #[must_use]
    pub fn with_answer(mut self, question: &str, rule: &str) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            question: Some(question.to_owned()),
            rule: Some(rule.to_owned()),
            ..ProblemExt::default()
        }));
        self
    }

    /// The same problem naming the limit the person reached, its value and the current usage
    /// (ADR 0081, decision 4).
    #[must_use]
    pub fn with_limit(mut self, limit: &str, in_use: Option<u64>, max: u64) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            limit: Some(LimitValue::Name(limit.to_owned())),
            in_use,
            max: Some(max),
            ..ProblemExt::default()
        }));
        self
    }

    /// 400.
    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, detail)
    }

    /// The unauthorized problem. Only the identity layer (`auth.rs`) answers it: the web sends a request
    /// again after one, which is safe only while no handler has run when it is answered
    /// (`tests/only_identity_answers_401.rs`).
    pub fn unauthorized(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, detail)
    }

    /// 404.
    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, detail)
    }

    /// 403.
    pub fn forbidden(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::FORBIDDEN, detail)
    }

    /// The same problem saying why a client should not retry (ADR 0087, decision 7):
    /// `prompt_signature_invalid` carries `invalid`; the finer reason is only logged.
    #[must_use]
    pub fn with_reason(mut self, reason: &str) -> Self {
        self.ext = Some(Box::new(ProblemExt {
            reason: Some(reason.to_owned()),
            ..self.ext.map(|ext| *ext).unwrap_or_default()
        }));
        self
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let body = serde_json::to_vec(&self).unwrap_or_default();
        let mut response = (status, body).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

/// Retry-After (seconds) sent with a 503 for a lost optimistic race: the next attempt re-reads.
const RETRY_AFTER_CONTENDED: u64 = 1;
/// Retry-After (seconds) sent with a 503 when nothing better is known.
pub(crate) const RETRY_AFTER_UNAVAILABLE: u64 = 5;

/// What a handler can `?`: an application failure, or a problem already shaped by the API
/// layer (a malformed query, an unknown route) that must keep its own status.
#[derive(Debug)]
pub enum ApiError {
    /// Mapped by [`Classify::class`] (RFC 9457, see [`problem_for`]).
    App(AppError),
    /// Already a problem.
    Problem(Problem),
}

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        ApiError::App(e)
    }
}

impl From<Problem> for ApiError {
    fn from(p: Problem) -> Self {
        ApiError::Problem(p)
    }
}

/// Whole seconds for a `Retry-After` header, rounded up, at least 1.
fn retry_after_secs(wait: Option<Duration>, default: u64) -> u64 {
    wait.map_or(default, |d| {
        d.as_secs().saturating_add(u64::from(d.subsec_nanos() > 0))
    })
    .max(1)
}

/// The problem of a refusal of the cloud-agent procedures (ADR 0131, decision 6).
fn cloud_agent_problem(refusal: &orch_app::CloudAgentRefusal) -> (Problem, Option<u64>) {
    use orch_app::CloudAgentRefusal as R;
    let detail = refusal.to_string();
    let coded = |status: StatusCode| {
        let problem = Problem::new(status, detail.clone());
        match refusal.code() {
            Some(code) => problem.with_code(code.as_str()),
            None => problem,
        }
    };
    match refusal {
        R::Off
        | R::NotFound
        | R::InvitationNotFound
        | R::MarketplaceOff
        | R::MarketplaceItemNotFound => (coded(StatusCode::NOT_FOUND), None),
        R::Invalid(issues) => {
            let problem = coded(StatusCode::UNPROCESSABLE_ENTITY);
            let problem = match issues.first() {
                Some(issue) => problem.with_field(&issue.field, issue.rule.as_str()),
                None => problem,
            };
            (problem, None)
        }
        R::Limit { limit, in_use } => (
            coded(StatusCode::CONFLICT).with_cloud_agent_limit(*limit, *in_use),
            None,
        ),
        R::Busy | R::InvitationLimit | R::NotShareable => (coded(StatusCode::CONFLICT), None),
        R::Unavailable => (
            coded(StatusCode::SERVICE_UNAVAILABLE),
            Some(RETRY_AFTER_UNAVAILABLE),
        ),
        // the platform refused the orchestrator, or a refusal added later: the deployment's fault,
        // in fixed words
        _ => (
            Problem::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
            None,
        ),
    }
}

/// The problem of a refusal of the procedures of shared projects (ADR 0139). The sentences hold no name and no id.
fn project_problem(refusal: orch_core::ProjectRefusal) -> Problem {
    use orch_core::ProjectRefusal as R;
    let status = match refusal {
        R::Off
        | R::NotFound
        | R::PersonNotFound
        | R::AgentNotFound
        | R::InvitationNotFound
        | R::NoPledge
        | R::OfferNotFound
        | R::ProposalNotFound => StatusCode::NOT_FOUND,
        R::Forbidden => StatusCode::FORBIDDEN,
        R::PledgeNeeded
        | R::Limit
        | R::PeopleLimit
        | R::AgentLimit
        | R::AgentNotShareable
        | R::ProposalClosed
        | R::StaleRevision
        | R::Busy => StatusCode::CONFLICT,
        R::Invalid(_) | R::BadStatement => StatusCode::UNPROCESSABLE_ENTITY,
        R::PayerUnavailable => StatusCode::SERVICE_UNAVAILABLE,
        // a refusal added later is a bug until it is mapped
        _ => return Problem::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
    };
    Problem::new(status, refusal.to_string()).with_code(refusal.code())
}

/// The problem of a refusal of the model key procedures (a person's own model key). The sentences hold no key, no
/// provider's word and no other person's data; a failure of the deployment is no code of the person's.
fn model_key_problem(refusal: &orch_app::ModelKeyRefusal) -> (Problem, Option<u64>) {
    use orch_app::ModelKeyRefusal as R;
    let detail = refusal.to_string();
    let coded = |status: StatusCode| {
        let problem = Problem::new(status, detail.clone());
        match refusal.code() {
            "" => problem,
            code => problem.with_code(code),
        }
    };
    match refusal {
        R::Off | R::NotFound => (coded(StatusCode::NOT_FOUND), None),
        R::Invalid { field } => (
            coded(StatusCode::UNPROCESSABLE_ENTITY).with_field(field, "invalid"),
            None,
        ),
        // the person is told `refused` or `unreachable` and no more: the provider's reason is no business of a route
        // that anyone could use to test a key
        R::Refused(_) => (
            coded(StatusCode::UNPROCESSABLE_ENTITY)
                .with_model_key_class(refusal.class_word().unwrap_or("refused")),
            None,
        ),
        R::Busy => (coded(StatusCode::CONFLICT), None),
        R::OwnerOnly => (coded(StatusCode::FORBIDDEN), None),
        R::RateLimited { retry_after_secs } => (
            coded(StatusCode::TOO_MANY_REQUESTS),
            Some(*retry_after_secs),
        ),
        R::Unavailable => (
            coded(StatusCode::SERVICE_UNAVAILABLE),
            Some(RETRY_AFTER_UNAVAILABLE),
        ),
        // the vault refused the orchestrator, or a refusal added later: the deployment's fault, in fixed
        // words
        _ => (
            Problem::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
            None,
        ),
    }
}

/// The problem an application failure becomes, and the `Retry-After` it carries.
///
/// The status follows the error's class (the design's table):
///
/// | class | status |
/// |---|---|
/// | `NotFound` | 404 |
/// | `Forbidden` | 403, the domain message, with `code: forbidden` |
/// | `Invalid` | 400, the domain message |
/// | `Rejected` | 409 |
/// | something well formed that cannot be done: a tool server that is unknown or not offered for the thread's agent, or too many (`AppError::Unprocessable`) | 422 |
/// | a model or a reasoning effort the agent's live card does not offer (`AppError::PickNotOffered`, ADR 0086) | 422 with `code: model_not_offered` or `reasoning_not_offered` and `offered` |
/// | a change of the person's list that cannot be made (`AppError::Arrangement`), a fork or a share of a child session's thread, or what a person asks of a helper session that its state or the card does not allow (ADR 0072) | 422 with `code: bad_anchor`, `code: nested_row`, `code: child_thread`, `child_mentions`, `session_closes_on_stop`, `not_child_thread`, `no_child_sessions`, `unknown_helper`, `bad_description`, `not_team_thread` or `bad_redirect` |
/// | a helper session that is closed, a start the agent has no context for, or four starts that wait, or a thread that notes 256 sessions (`AppError::Blocked`) | 409 with `code: session_closed`, `no_context`, `too_many_starts` or `too_many_sessions`; a team's hand-off or checkpoint that no longer waits for the person's answer (ADR 0074), 409 `no_pending_handoff`, `stale_handoff`, `no_pending_checkpoint` or `stale_checkpoint` |
/// | a message while a Stop & send holds one, when either carries a prompt signature (`AppError::Blocked`, ADR 0087) | 409 with `code: stop_pending` |
/// | a cut the thread does not allow (`AppError::Fork`) | 422 for a point that is not in the log or not a person's message, 409 with `code: turn_open` for a turn that is still going on |
/// | sharing under a `disabled` cap (`AppError::SharingDisabled`) | 403 with `code: sharing_disabled` |
/// | a person who spent the token allowance of their roles for the month (`AppError::AllowanceSpent`, ADR 0081) | 403 with `code: allowance_spent` |
/// | a share above the cap (`AppError::OverCap`), a new link for a thread that is not shared (`AppError::NotShared`) | 409 with `code: over_cap`, `code: not_shared` |
/// | a delete of a thread that works (`AppError::ThreadActive`) | 409 with `code: thread_active` |
/// | a file the retention sweep erased for age (`AppError::FileErased`, ADR 0094) | 410 with `code: file_erased` |
/// | a refusal about people's own MCP servers (`AppError::UserTool`, ADR 0046) | 404 off or no such server, 409 `too_many_servers` or `stale_revision`, 422 `credentials_not_kept`, `oauth_not_configured`, `egress_refused`, `tool_server_needs_auth` or `tool_server_unavailable` (an attach of a server of the person's own that is not ready), 400 `url_refused`, 503 `broker_down` or `authorization_unavailable` + `Retry-After: 5`, 503 + `Retry-After: 1` and no code when other requests kept changing the server (`Busy`) |
/// | a refusal about a person's own links to external accounts (`AppError::Link`, ADR 0064) | 404 when linking is not configured, and 404 `unknown_flow` for a state that is unknown, used, ended or another person's, 409 `account_taken`, 422 `redirect_not_listed`, `no_refresh_token` or `authorization_refused`, 503 `provider_unavailable` or `links_unavailable` + `Retry-After: 5` |
/// | a refusal about a person's own push devices (`AppError::Device`, ADR 0077) | 404 `notifications_disabled`, 409 `too_many_devices`, 422 `invalid_endpoint` or `channel_unavailable`, 503 `notifications_unavailable` + `Retry-After: 5` |
/// | a refusal of the sign-up gate (`AppError::Signup`, issue #295) | 403 `signup_closed` (a person who was not admitted starts a thread or sends a message), 403 `invitation_invalid` (every way a redemption fails), 403 `signup_denied` (the operator's hook said no), 403 `verification_required` (with `signup.mode: verify`, the hook did not allow the person's first run on an agent that needs a proof), 404 `signup_disabled`, 409 `too_many_invitations`, 503 `signup_unavailable` or `signup_hook_unavailable` + `Retry-After: 5` |
/// | a refusal of the kill switch (`AppError::Block`, issue #295) | 403 `person_blocked` (a person who is blocked starts a thread, sends a message, forks or erases their account), 404 `kill_switch_disabled`, 409 `already_blocked`, 503 `kill_switch_unavailable` + `Retry-After: 5` |
/// | a refusal about limits (`AppError::Limits`, issue #282) | 404 `limits_disabled`, 503 `limits_unavailable` + `Retry-After: 5` |
/// | a refusal about a person's memory (`AppError::Memory`, ADR 0091) | 404 `memory_disabled`, 400 `invalid` or `too_long` (a note's words), 409 `too_many` (200 notes) or `too_many_agents`, 503 `memory_unavailable` + `Retry-After: 5` |
/// | a refusal about a person's own API keys (`AppError::ApiKey`, ADR 0083) | 404 `api_keys_disabled`, 409 `too_many_api_keys`, 422 `scope_not_grantable` or `follow_roles_unavailable`, 503 `api_keys_unavailable` + `Retry-After: 5` |
/// | a refusal to erase an account (`AppError::Account`, ADR 0098) | 400 `confirmation_mismatch` (nothing was touched), 409 `account_busy` (a thread of the person works) |
/// | a rule of the `limits` section (`AppError::LimitReached`, ADR 0081, issue #282): a message over `messages_per_minute`, `messages_per_hour` or `messages_per_day`, a job past `runs_at_once` after its wait, a thread past `threads`, a file past `file_storage_bytes`, an agent whose sandbox is over `sandbox_cpu_millis` or `sandbox_memory_bytes` (`inUse` is the agent's size, absent when unknown; `Retry-After` 60), an agent that may run commands once `sandbox_seconds_per_day` or `sandbox_seconds_per_month` is spent (`Retry-After` until the UTC day or month ends), or tokens held with `onExceed: pause` (`tokens_per_month` until the month turns) | 429 with `Retry-After` (the seconds until the oldest message leaves the window, the rule's wait, the turn of the month, or a fixed 60 for `threads` and `file_storage_bytes`) and `code: over_limit`, `limit`, `inUse`, `max`; nothing is written and no job fails |
/// | a call about a shared project refused (`AppError::Project`, ADR 0139) | the codes of `docs/api/shared-projects-v1/refusals.md` |
/// | a call about a person's own skills refused (`AppError::SkillLibrary`, ADR 0140) | 404 `skill_library_off` or `skill_not_found`, 422 `skill_invalid` with `field` and `rule`, 409 `skill_name_taken`, `skill_limit`, `skill_library_full` or `skill_changed`, 503 `skill_library_unavailable` + `Retry-After: 5` |
/// | a cloud-agent call refused (`AppError::CloudAgent`, ADR 0131) | 404 `cloud_agents_off` (no `cloudAgents` section) or `cloud_agent_not_found` (another person's id included), 404 `skill_marketplace_off` (no `marketplace.skills`) or `skill_marketplace_item_not_found`, 422 `cloud_agent_invalid` with `field` and `rule`, 409 `cloud_agent_limit` with `limit` and `inUse` or `cloud_agent_busy` (the person's other create or delete held the lock for 30 s), 503 + `Retry-After: 5` when the platform is unavailable, 500 when it refused the orchestrator |
/// | a model key call refused (`AppError::ModelKey`, a person's own model key) | 404 `model_keys_off` (no `cloudAgents.ownKeys` section) or `model_key_not_found`, 422 `model_key_invalid` with `field` (`provider`, `key`, `dailyTokens`), 422 `model_key_refused` with `class` (`refused` or `unreachable`), 409 `model_key_busy`, 429 `model_key_rate_limited` + `Retry-After` (ten offers an hour), 403 `model_key_owner_only` (a run that is not the key owner's on a Kombi with an own model), 503 + `Retry-After: 5` when the vault, the gateway or the store is unavailable, 500 when the vault refused the orchestrator |
/// | `Conflict` | 503 + `Retry-After: 1` |
/// | `Transient` (the store) | 503 + `Retry-After: 5` |
/// | the agent registry cannot say whether an agent exists | 503 "the agent registry is unreachable" + `Retry-After: 5` |
/// | the live card of an agent cannot be read, and the request needs to know whether it honours an access tier (`AppError::CardUnavailable`, ADR 0061) | 503 "the card of the agent <id> could not be read" + `Retry-After: 5` |
/// | the person's own agent is not ready within the wait-ready bound (`AppError::AgentNotReady`, ANR-806) | 503 `code: agent_not_ready`, "your <kind> agent is not ready after <n>s" + `Retry-After: 5`; nothing was written |
/// | the platform cannot make or wake the person's own agent (`AppError::Provisioning`) | 503 "your <kind> agent could not be made ready" + `Retry-After: 5` when it may pass (the platform is down or the agent is being deleted), 500 when the platform refused the orchestrator or its form, or (`ProvisionError::AccountNotOpaque`, ADR 0108) when the person is not an account id (their `sub` is outside its alphabet; startup requires `auth.jwt.userClaim: sub`); nothing was written and the platform was not asked |
/// | the person's own agent is blocked for a reason that waiting cannot fix (`AppError::Provisioning` with `ProvisionError::Blocked`, ANR-1062: `NameConflict`, `CNPGNotInstalled`) | 500 `code: agent_blocked`, "your <kind> agent is blocked: <reason>"; the reason is the platform's condition reason, no secret; nothing was written |
/// | an agent that rate limits | 503 + its `Retry-After` |
/// | any other agent failure | 502 |
/// | `Corrupt`, `Internal`, anything else | 500 |
///
/// The detail of a 5xx is fixed text; the cause is logged, never sent.
pub(crate) fn problem_for(err: &AppError) -> (Problem, Option<u64>) {
    let class = err.class();
    if let AppError::Upstream { agent, source } = err {
        tracing::warn!(%agent, error = %report(err), class = ?class, "an agent failed a request");
        return if class == ErrorClass::RateLimited {
            let secs = retry_after_secs(source.retry_after(), RETRY_AFTER_UNAVAILABLE);
            (
                Problem::new(StatusCode::SERVICE_UNAVAILABLE, err.to_string()),
                Some(secs),
            )
        } else {
            (Problem::new(StatusCode::BAD_GATEWAY, err.to_string()), None)
        };
    }
    if matches!(err, AppError::RegistryUnavailable { .. }) {
        // The caller did nothing wrong and the cause is not storage: say what is down. The
        // detail is fixed text; the source and the reason are logged.
        tracing::warn!(error = %report(err), "the agent registry could not be read");
        return (
            Problem::new(StatusCode::SERVICE_UNAVAILABLE, err.to_string()),
            Some(retry_after_secs(err.retry_after(), RETRY_AFTER_UNAVAILABLE)),
        );
    }
    if matches!(err, AppError::CardUnavailable { .. }) {
        // The caller did nothing wrong and nothing was written: the agent's card is not there, so
        // whether it honours the tier cannot be said. The detail names the agent and no URL.
        tracing::warn!(error = %report(err), "an agent card could not be read to check the access tier");
        return (
            Problem::new(StatusCode::SERVICE_UNAVAILABLE, err.to_string()),
            Some(retry_after_secs(err.retry_after(), RETRY_AFTER_UNAVAILABLE)),
        );
    }
    // The person's own agent is blocked for a reason that waiting cannot fix (ANR-1062): the
    // deployment's to repair, a 500. The reason is a platform condition reason (`NameConflict`),
    // which holds no secret and no address, so the detail names it.
    if let AppError::Provisioning {
        kind,
        source: ProvisionError::Blocked { reason },
    } = err
    {
        tracing::error!(error = %report(err), "the person's own agent is blocked");
        return (
            Problem::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("your {kind} agent is blocked: {}", reason.as_str()),
            )
            .with_code("agent_blocked"),
            None,
        );
    }
    // The person's own agent (ANR-806): not ready in time, or the platform could not make it. The
    // caller did nothing wrong and nothing was written; the detail names the kind and, for a wait
    // that ran out, the bound, and never the platform's address or answer (those are logged).
    if matches!(
        err,
        AppError::AgentNotReady { .. }
            | AppError::Provisioning {
                source: ProvisionError::Unavailable { .. }
                    | ProvisionError::NotReady { .. }
                    | ProvisionError::Deleting,
                ..
            }
    ) {
        tracing::warn!(error = %report(err), "the person's own agent is not ready");
        let problem = Problem::new(StatusCode::SERVICE_UNAVAILABLE, err.to_string());
        let problem = if matches!(err, AppError::AgentNotReady { .. }) {
            problem.with_code("agent_not_ready")
        } else {
            problem
        };
        return (
            problem,
            Some(retry_after_secs(err.retry_after(), RETRY_AFTER_UNAVAILABLE)),
        );
    }
    // A limit of the person's role (ADR 0081, decision 4): 429 with `Retry-After` (the seconds
    // until the oldest message leaves the window, or the role's admission wait), and a body that
    // names the limit, its value and the current usage.
    if let AppError::LimitReached {
        limit,
        in_use,
        max,
        retry_after,
    } = err
    {
        let problem = Problem::new(StatusCode::TOO_MANY_REQUESTS, err.to_string())
            .with_code("over_limit")
            .with_limit(limit, *in_use, *max);
        return (problem, Some(retry_after_secs(Some(*retry_after), 60)));
    }
    if let AppError::Fork(fork) = err {
        // A cut the thread does not allow: the request is well formed, what it names is not there
        // (422), or not yet (409, `turn_open`).
        return match fork {
            ForkError::OutOfRange | ForkError::NotAMessage => (
                Problem::new(StatusCode::UNPROCESSABLE_ENTITY, err.to_string()),
                None,
            ),
            ForkError::TurnOpen => (
                Problem::new(StatusCode::CONFLICT, err.to_string()).with_code("turn_open"),
                None,
            ),
        };
    }
    // A pick the agent's card does not offer (ADR 0086): the code a client acts on, and what is
    // offered. The detail names the pick the person made and nothing of the card but its list.
    if let AppError::PickNotOffered(refusal) = err {
        let mut problem = Problem::new(StatusCode::UNPROCESSABLE_ENTITY, refusal.to_string())
            .with_code(refusal.code());
        problem.ext = Some(Box::new(ProblemExt {
            offered: Some(refusal.offered().to_vec()),
            ..ProblemExt::default()
        }));
        return (problem, None);
    }
    // An answer to a question set that breaks a rule (`questions/v1`, ADR 0129): 422 with the
    // contract's closed code, the question it concerns and a sentence for the person.
    if let AppError::Answer(refused) = err {
        let mut problem = Problem::new(StatusCode::UNPROCESSABLE_ENTITY, refused.detail.clone())
            .with_code(refused.code.as_str());
        if let Some(question) = &refused.question {
            problem.ext = Some(Box::new(ProblemExt {
                question: Some(question.clone()),
                ..ProblemExt::default()
            }));
        }
        return (problem, None);
    }
    if let AppError::Unprocessable(detail) = err {
        return (
            Problem::new(StatusCode::UNPROCESSABLE_ENTITY, detail.clone()),
            None,
        );
    }
    // A person's own file (ADR 0067, slice 12): each refusal has the status and the code the
    // contract names, and a deployment with no store is a cause that clears, not a client's fault.
    if let AppError::Attachment(refusal) = err {
        let (status, retry) = match refusal {
            AttachmentRefusal::TooLarge { .. } => (StatusCode::PAYLOAD_TOO_LARGE, None),
            AttachmentRefusal::Empty
            | AttachmentRefusal::BadMediaType
            | AttachmentRefusal::BadFilename => (StatusCode::BAD_REQUEST, None),
            // a deployment that has not switched parts on: the same for every request until it
            // does, so not a thing to retry
            AttachmentRefusal::PartsOff => (StatusCode::UNPROCESSABLE_ENTITY, None),
            AttachmentRefusal::NoStore => (
                StatusCode::SERVICE_UNAVAILABLE,
                Some(RETRY_AFTER_UNAVAILABLE),
            ),
        };
        return (
            Problem::new(status, refusal.to_string()).with_code(refusal.code()),
            retry,
        );
    }
    // The person's list (ADR 0042): well formed, what it names is in the way, and the client acts on
    // which.
    if let AppError::Arrangement { code, detail } = err {
        return (
            Problem::new(StatusCode::UNPROCESSABLE_ENTITY, detail.clone()).with_code(code),
            None,
        );
    }
    // A helper session (ADR 0072, S3): what is in the way has a code of its own.
    if let AppError::Blocked { code, detail } = err {
        return (
            Problem::new(StatusCode::CONFLICT, detail.clone()).with_code(code),
            None,
        );
    }
    // People's own MCP servers (ADR 0046): what a client acts on has a code of its own. The detail of
    // a refusal names no URL, no secret and no other person's data.
    if let AppError::UserTool(refusal) = err {
        return user_tool_problem(refusal);
    }
    // A person's own links to external accounts (ADR 0064): a code of their own, and sentences that hold
    // no state, code, token, id or login.
    if let AppError::Link(refusal) = err {
        return crate::links::link_problem(refusal);
    }
    // A person's own cloud agents (ADR 0131, decision 6): the closed codes. The sentences hold no word of
    // a form and no id; a failure of the platform is no code of the person's.
    if let AppError::CloudAgent(refusal) = err {
        return cloud_agent_problem(refusal);
    }
    // A person's own skills (ADR 0140): the closed codes. The sentences hold no word of a skill.
    if let AppError::SkillLibrary(refusal) = err {
        return crate::my_skills::skill_library_problem(refusal);
    }
    // A shared project (ADR 0139): the closed codes.
    if let AppError::Project(refusal) = err {
        return (project_problem(*refusal), None);
    }
    // A person's own model key: the closed codes. The sentences hold no key.
    if let AppError::ModelKey(refusal) = err {
        return model_key_problem(refusal);
    }
    // A person's own push devices (ADR 0077): a code of their own, and sentences that hold no address, key or
    // label.
    if let AppError::Device(refusal) = err {
        return crate::devices::device_problem(refusal);
    }
    // A person's own API keys (ADR 0083): a code of their own, and sentences that hold no key or name.
    if let AppError::ApiKey(refusal) = err {
        return crate::api_keys::api_key_problem(refusal);
    }
    // The sign-up gate (issue #295): codes of its own, and sentences that hold no address, person or token.
    if let AppError::Signup(refusal) = err {
        return crate::signup::signup_problem(refusal);
    }
    // The kill switch (issue #295): codes of its own, and sentences that hold no person and no reason.
    if let AppError::Block(refusal) = err {
        return crate::blocks::block_problem(refusal);
    }
    // The limits (issue #282): codes of their own, and sentences that hold no person.
    if let AppError::Limits(refusal) = err {
        return crate::profiles::limits_problem(refusal);
    }
    // A person's memory (ADR 0091): codes of its own, and sentences that hold no note's words.
    if let AppError::Memory(refusal) = err {
        return crate::memory::memory_problem(refusal);
    }
    // Erasing an account (ADR 0098): a confirmation that is not the key, a job that works. The sentences
    // hold no key and no title; a busy account says how many threads work and no more.
    if let AppError::Account(refusal) = err {
        let (status, code) = match refusal {
            orch_app::AccountRefusal::ConfirmationMismatch => {
                (StatusCode::BAD_REQUEST, "confirmation_mismatch")
            }
            orch_app::AccountRefusal::Busy { .. } => (StatusCode::CONFLICT, "account_busy"),
            // a refusal added later is a bug until it is mapped
            _ => {
                return (
                    Problem::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
                    None,
                );
            }
        };
        return (
            Problem::new(status, refusal.to_string()).with_code(code),
            None,
        );
    }
    // A person's prompt library (ADR 0070): every refusal has its own code, and names positions and
    // ids and never a word of a prompt or an answer.
    if let AppError::Prompt(refusal) = err {
        return (prompt_problem(refusal), None);
    }
    // A person's team presets (ADR 0074): a code of their own, positions and never a word of a preset.
    if let AppError::TeamPreset(refusal) = err {
        return (team_preset_problem(refusal), None);
    }
    // A person's schedules (issue #414): a 422 with the refusal's code and the field it is about, and
    // never a word of the prompt.
    if let AppError::Schedule(refusal) = err {
        return (
            Problem::new(StatusCode::UNPROCESSABLE_ENTITY, refusal.to_string())
                .with_code(refusal.code())
                .with_place(refusal.at(), None),
            None,
        );
    }
    if let AppError::TooManySchedules { .. } = err {
        return (
            Problem::new(StatusCode::CONFLICT, err.to_string()).with_code("too_many_schedules"),
            None,
        );
    }
    // Sharing (ADR 0040): what a client acts on has a code of its own.
    match err {
        AppError::SharingDisabled => {
            return (
                Problem::forbidden("sharing is disabled in this deployment")
                    .with_code("sharing_disabled"),
                None,
            );
        }
        // The allowance of the person's roles for the period is spent (ADR 0081): nothing was sent
        // to an agent; the body names the limit and what the person used.
        AppError::AllowanceSpent { .. } => {
            return (
                Problem::forbidden(err.to_string()).with_code("allowance_spent"),
                None,
            );
        }
        AppError::OverCap { cap } => {
            return (
                Problem::new(
                    StatusCode::CONFLICT,
                    format!("this deployment shares at most {cap}"),
                )
                .with_code("over_cap"),
                None,
            );
        }
        AppError::NotShared => {
            return (
                Problem::new(StatusCode::CONFLICT, "the thread is not shared")
                    .with_code("not_shared"),
                None,
            );
        }
        // A file the retention sweep erased for age (ADR 0094): the log still names it.
        AppError::FileErased => {
            return (
                Problem::new(StatusCode::GONE, err.to_string()).with_code("file_erased"),
                None,
            );
        }
        // A thread that works is not deleted (ADR 0043): the client offers to stop it first.
        AppError::ThreadActive(_) => {
            return (
                Problem::new(StatusCode::CONFLICT, err.to_string()).with_code("thread_active"),
                None,
            );
        }
        _ => {}
    }
    if let AppError::Forbidden { detail, .. } = err {
        return (
            Problem::forbidden(detail.clone()).with_code("forbidden"),
            None,
        );
    }
    match class {
        ErrorClass::NotFound => (Problem::not_found("no such thread"), None),
        ErrorClass::Invalid => (Problem::bad_request(err.to_string()), None),
        ErrorClass::Rejected => {
            let detail = match err {
                AppError::Finished => {
                    "This card belongs to a finished request; write a message to start the next one"
                        .to_owned()
                }
                other => other.to_string(),
            };
            (Problem::new(StatusCode::CONFLICT, detail), None)
        }
        ErrorClass::Conflict => (
            Problem::new(
                StatusCode::SERVICE_UNAVAILABLE,
                "the thread is busy; try again",
            ),
            Some(retry_after_secs(err.retry_after(), RETRY_AFTER_CONTENDED)),
        ),
        ErrorClass::Transient | ErrorClass::RateLimited => {
            tracing::error!(error = %report(err), class = ?class, "storage is unavailable");
            (
                Problem::new(StatusCode::SERVICE_UNAVAILABLE, "storage is unavailable"),
                Some(retry_after_secs(err.retry_after(), RETRY_AFTER_UNAVAILABLE)),
            )
        }
        // `Corrupt`, `Internal`, and any class added later: a bug or a broken deployment.
        _ => {
            tracing::error!(error = %report(err), class = ?class, "request failed");
            (
                Problem::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
                None,
            )
        }
    }
}

/// The problem a refusal of the prompt library becomes.
fn prompt_problem(refusal: &PromptRefusal) -> Problem {
    let status = match refusal {
        PromptRefusal::NotFound => StatusCode::NOT_FOUND,
        PromptRefusal::Invalid(_) => StatusCode::BAD_REQUEST,
        PromptRefusal::NameTaken | PromptRefusal::TooMany { .. } | PromptRefusal::StaleRevision => {
            StatusCode::CONFLICT
        }
        PromptRefusal::InvalidAnswer(_) | PromptRefusal::RenderedTooLong => {
            StatusCode::UNPROCESSABLE_ENTITY
        }
        // a refusal added later: a bug until it is mapped, and not a client's mistake
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let mut problem = Problem::new(status, refusal.to_string());
    if let Some(code) = refusal.code() {
        problem = problem.with_code(code);
    }
    match refusal {
        PromptRefusal::Invalid(e) => problem.with_place(&e.at, e.offset),
        PromptRefusal::InvalidAnswer(a) => problem.with_answer(a.question_text(), a.rule),
        _ => problem,
    }
}

/// The problem a refusal of the team presets becomes.
fn team_preset_problem(refusal: &TeamPresetRefusal) -> Problem {
    let status = match refusal {
        TeamPresetRefusal::NotFound => StatusCode::NOT_FOUND,
        TeamPresetRefusal::Invalid(_) => StatusCode::BAD_REQUEST,
        TeamPresetRefusal::AgentRefused { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        TeamPresetRefusal::NameTaken
        | TeamPresetRefusal::TooMany { .. }
        | TeamPresetRefusal::StaleRevision => StatusCode::CONFLICT,
        // a refusal added later: a bug until it is mapped, and not a client's mistake
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let mut problem = Problem::new(status, refusal.to_string());
    if let Some(code) = refusal.code() {
        problem = problem.with_code(code);
    }
    match refusal {
        TeamPresetRefusal::Invalid(e) => problem.with_place(&e.at, None),
        TeamPresetRefusal::AgentRefused { at } => problem.with_place(at, None),
        _ => problem,
    }
}

/// The problem a refusal about people's own servers becomes, and its `Retry-After`.
fn user_tool_problem(refusal: &UserToolRefusal) -> (Problem, Option<u64>) {
    let (status, retry) = match refusal {
        UserToolRefusal::Off | UserToolRefusal::NotFound => (StatusCode::NOT_FOUND, None),
        UserToolRefusal::TooMany { .. } | UserToolRefusal::StaleRevision => {
            (StatusCode::CONFLICT, None)
        }
        // well formed, and what it names cannot be done here: the deployment keeps no credentials,
        // has no address for the callback, or a URL the authorization needs is refused by the guard
        UserToolRefusal::NoCredentials
        | UserToolRefusal::OAuthNotConfigured
        | UserToolRefusal::EgressRefused { .. } => (StatusCode::UNPROCESSABLE_ENTITY, None),
        // attaching a server of the person's own that is not ready: a call to action or a cause that
        // clears, and the code says which
        UserToolRefusal::NotReady { .. } => (StatusCode::UNPROCESSABLE_ENTITY, None),
        UserToolRefusal::UrlRefused { .. } => (StatusCode::BAD_REQUEST, None),
        UserToolRefusal::CredentialsUnavailable | UserToolRefusal::AuthorizationUnavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some(RETRY_AFTER_UNAVAILABLE),
        ),
        // the sentence is about the server: "the thread is busy" is for a thread's own contention
        UserToolRefusal::Busy => (StatusCode::SERVICE_UNAVAILABLE, Some(RETRY_AFTER_CONTENDED)),
        // a refusal added later: a bug until it is mapped, and not a client's mistake
        _ => (StatusCode::INTERNAL_SERVER_ERROR, None),
    };
    let problem = Problem::new(status, refusal.to_string());
    (
        match refusal.code() {
            Some(code) => problem.with_code(code),
            None => problem,
        },
        retry,
    )
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match self {
            ApiError::Problem(p) => p.into_response(),
            ApiError::App(e) => {
                let (problem, retry_after) = problem_for(&e);
                let mut response = problem.into_response();
                if let Some(secs) = retry_after {
                    response
                        .headers_mut()
                        .insert(header::RETRY_AFTER, HeaderValue::from(secs));
                }
                response
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use orch_app::OwnReason;
    use orch_core::{AgentId, ThreadState, TransitionError};
    use orch_ports::{AgentError, RegistryError, StoreError};

    use super::*;

    fn io(msg: &str) -> std::io::Error {
        std::io::Error::other(msg.to_owned())
    }

    fn respond(e: impl Into<ApiError>) -> Response {
        e.into().into_response()
    }

    fn retry_after(r: &Response) -> Option<&str> {
        r.headers()
            .get(header::RETRY_AFTER)
            .map(|v| v.to_str().unwrap())
    }

    #[test]
    fn a_deployment_that_keeps_parts_off_refuses_them_422_with_its_code_and_no_retry() {
        let (problem, retry) =
            problem_for(&AppError::Attachment(orch_app::AttachmentRefusal::PartsOff));
        assert_eq!(problem.status, 422);
        assert_eq!(problem.code.as_deref(), Some("parts_unavailable"));
        assert_eq!(
            retry, None,
            "the same run is refused until the setting changes"
        );
    }

    #[test]
    fn a_helper_sessions_refusals_carry_their_codes() {
        for (error, status, code) in [
            (
                AppError::blocked("session_closed", "closed"),
                409,
                "session_closed",
            ),
            (AppError::blocked("no_context", "first"), 409, "no_context"),
            (
                AppError::blocked("too_many_starts", "wait"),
                409,
                "too_many_starts",
            ),
            (
                AppError::arrangement("child_mentions"),
                422,
                "child_mentions",
            ),
            (
                AppError::arrangement("session_closes_on_stop"),
                422,
                "session_closes_on_stop",
            ),
            (
                AppError::arrangement("not_child_thread"),
                422,
                "not_child_thread",
            ),
            (
                AppError::arrangement("no_child_sessions"),
                422,
                "no_child_sessions",
            ),
        ] {
            let (problem, retry) = problem_for(&error);
            assert_eq!(problem.status, status, "{error}");
            assert_eq!(problem.code.as_deref(), Some(code), "{error}");
            assert_eq!(retry, None);
        }
    }

    #[test]
    fn status_mapping_table() {
        let coder = AgentId::new("coder");
        let table: Vec<(AppError, u16, Option<&str>)> = vec![
            (AppError::NotFound, 404, None),
            (AppError::Store(StoreError::NotFound), 404, None),
            (AppError::Invalid("bad".into()), 400, None),
            (AppError::Unprocessable("no server `x`".into()), 422, None),
            (AppError::arrangement("bad_anchor"), 422, None),
            (AppError::arrangement("nested_row"), 422, None),
            (AppError::child_thread(), 422, None),
            (AppError::arrangement("child_mentions"), 422, None),
            (AppError::arrangement("session_closes_on_stop"), 422, None),
            (AppError::arrangement("not_child_thread"), 422, None),
            (AppError::blocked("session_closed", "closed"), 409, None),
            (AppError::Finished, 409, None),
            (
                AppError::Transition(TransitionError::InvalidInState {
                    state: ThreadState::Queued,
                    input: "cancel",
                }),
                409,
                None,
            ),
            (
                AppError::LimitReached {
                    limit: "messages_per_minute",
                    in_use: Some(2),
                    max: 2,
                    retry_after: Duration::from_secs(30),
                },
                429,
                Some("30"),
            ),
            (
                AppError::LimitReached {
                    limit: "threads",
                    in_use: Some(20),
                    max: 20,
                    retry_after: Duration::from_secs(60),
                },
                429,
                Some("60"),
            ),
            (
                AppError::LimitReached {
                    limit: "file_storage_bytes",
                    in_use: Some(1_000),
                    max: 1_000,
                    retry_after: Duration::from_secs(60),
                },
                429,
                Some("60"),
            ),
            (AppError::Contended, 503, Some("1")),
            (AppError::Store(StoreError::VersionConflict), 503, Some("1")),
            (
                AppError::Store(StoreError::unavailable(io("pool timed out"))),
                503,
                Some("5"),
            ),
            (AppError::Store(StoreError::corrupt("bad row")), 500, None),
            (
                AppError::Store(StoreError::internal(io("syntax error"))),
                500,
                None,
            ),
            (AppError::internal("broken"), 500, None),
            (
                AppError::upstream(&coder, AgentError::unreachable("card")),
                502,
                None,
            ),
            (
                AppError::upstream(&coder, AgentError::unauthenticated("401")),
                502,
                None,
            ),
            (
                AppError::upstream(&coder, AgentError::Rejected("nope".into())),
                502,
                None,
            ),
            (
                AppError::upstream(
                    &coder,
                    AgentError::RateLimited {
                        retry_after: Some(Duration::from_millis(7_200)),
                    },
                ),
                503,
                Some("8"),
            ),
            (
                AppError::upstream(&coder, AgentError::RateLimited { retry_after: None }),
                503,
                Some("5"),
            ),
            (
                AppError::RegistryUnavailable {
                    source: RegistryError::unavailable("platform", "could not be reached"),
                },
                503,
                Some("5"),
            ),
        ];
        for (err, status, retry) in table {
            let label = format!("{err:?}");
            let r = respond(err);
            assert_eq!(r.status().as_u16(), status, "{label}");
            // the web sends a request again after a 401: an error of a handler is never one (an agent's own 401 is a 502)
            assert_ne!(status, 401, "{label}");
            assert_eq!(retry_after(&r), retry, "{label}");
            assert_eq!(
                r.headers().get(header::CONTENT_TYPE).unwrap(),
                "application/problem+json",
                "{label}"
            );
        }
    }

    #[test]
    fn a_problem_passed_through_keeps_its_status() {
        assert_eq!(respond(Problem::not_found("no such route")).status(), 404);
        assert_eq!(respond(Problem::unauthorized("who?")).status(), 401);
        assert_eq!(
            respond(Problem::new(StatusCode::METHOD_NOT_ALLOWED, "no")).status(),
            405
        );
        assert_eq!(respond(Problem::bad_request("x")).status(), 400);
    }

    #[test]
    fn the_detail_of_a_5xx_is_fixed_text_never_the_cause() {
        let secret = "postgres://user:hunter2@db.internal/orch";
        for err in [
            AppError::Store(StoreError::unavailable(io(secret))),
            AppError::Store(StoreError::internal(io(secret))),
            AppError::Store(StoreError::corrupt_with("row", io(secret))),
            AppError::upstream(
                &AgentId::new("coder"),
                AgentError::unreachable("card").with_source(io(secret)),
            ),
            AppError::RegistryUnavailable {
                source: RegistryError::unavailable("platform", "the registry could not be reached")
                    .with_source(io(secret)),
            },
        ] {
            let (problem, _) = problem_for(&err);
            let text = serde_json::to_string(&problem).unwrap();
            assert!(!text.contains("hunter2"), "{text}");
            assert!(!text.contains("db.internal"), "{text}");
        }
        let (problem, _) = problem_for(&AppError::upstream(
            &AgentId::new("coder"),
            AgentError::unreachable("card"),
        ));
        assert_eq!(
            problem.detail.as_deref(),
            Some("agent coder is unavailable")
        );
        let (problem, _) = problem_for(&AppError::RegistryUnavailable {
            source: RegistryError::unavailable("platform", "the registry could not be reached"),
        });
        assert_eq!(
            problem.detail.as_deref(),
            Some("the agent registry is unreachable")
        );
    }

    #[test]
    fn a_server_that_keeps_changing_is_a_503_that_does_not_blame_a_thread() {
        // an add or an edit of one of the person's own servers that another request kept winning
        // against (ADR 0046): the sentence for a thread's own contention does not fit it
        let (problem, retry_after) = problem_for(&AppError::UserTool(UserToolRefusal::Busy));
        assert_eq!(problem.status, 503);
        assert_eq!(
            problem.detail.as_deref(),
            Some("the server is being changed by another request; try again")
        );
        assert_eq!(retry_after, Some(1));
        assert!(problem.code.is_none());
        // the thread's own contention says what it always said
        let (problem, retry_after) = problem_for(&AppError::Contended);
        assert_eq!(
            problem.detail.as_deref(),
            Some("the thread is busy; try again")
        );
        assert_eq!(retry_after, Some(1));
    }

    #[test]
    fn attaching_a_server_that_is_not_ready_is_a_422_whose_code_says_whether_the_person_can_act() {
        // ADR 0046, decision 4: a call to action, or a cause that clears by itself
        for (reason, code) in [
            (OwnReason::NotConnected, "tool_server_needs_auth"),
            (OwnReason::Reauthorize, "tool_server_needs_auth"),
            (OwnReason::Disconnected, "tool_server_needs_auth"),
            (OwnReason::NotPermitted, "tool_server_unavailable"),
            (OwnReason::EgressRefused, "tool_server_unavailable"),
            (OwnReason::BrokerDown, "tool_server_unavailable"),
        ] {
            let (problem, retry_after) =
                problem_for(&AppError::UserTool(UserToolRefusal::NotReady {
                    id: "u-abcdefghij".to_owned(),
                    reason,
                }));
            assert_eq!(problem.status, 422, "{reason:?}");
            assert_eq!(problem.code.as_deref(), Some(code), "{reason:?}");
            assert_eq!(retry_after, None);
            let detail = problem.detail.unwrap();
            assert!(detail.contains("u-abcdefghij"), "{detail}");
            assert!(detail.contains(reason.sentence()), "{detail}");
        }
    }

    #[test]
    fn an_unreadable_card_is_a_503_that_can_be_retried_and_says_which_agent() {
        let (problem, retry_after) = problem_for(&AppError::CardUnavailable {
            agent: AgentId::new("coder"),
        });
        assert_eq!(problem.status, 503);
        assert_eq!(
            problem.detail.as_deref(),
            Some("the card of the agent coder could not be read")
        );
        assert_eq!(retry_after, Some(5));
        // a tier that is not allowed is a 422 and says so
        let (problem, retry_after) = problem_for(&AppError::Unprocessable(
            "this agent does not take the tier 'plan'".to_owned(),
        ));
        assert_eq!(problem.status, 422);
        assert_eq!(retry_after, None);
    }

    #[test]
    fn an_own_agent_that_is_not_ready_is_a_503_that_names_the_bound_and_not_the_platform() {
        use orch_ports::AgentState;
        use std::time::Duration;

        let (problem, retry_after) = problem_for(&AppError::AgentNotReady {
            kind: "coder",
            waited: Duration::from_secs(120),
            last: Some(AgentState::Saving),
        });
        assert_eq!(problem.status, 503);
        assert_eq!(problem.code.as_deref(), Some("agent_not_ready"));
        assert_eq!(
            problem.detail.as_deref(),
            Some("your coder agent is not ready after 120s")
        );
        assert_eq!(retry_after, Some(5));

        // the platform down: a 503 too, with no code and no word of the platform's answer
        let (problem, retry_after) = problem_for(&AppError::Provisioning {
            kind: "coder",
            source: ProvisionError::unavailable("https://platform.internal answered 502"),
        });
        assert_eq!(problem.status, 503);
        assert_eq!(
            problem.detail.as_deref(),
            Some("your coder agent could not be made ready")
        );
        assert_eq!(retry_after, Some(5));

        // the platform refusing the orchestrator is the deployment's fault: a 500, not the person's
        let (problem, retry_after) = problem_for(&AppError::Provisioning {
            kind: "coder",
            source: ProvisionError::Refused,
        });
        assert_eq!(problem.status, 500);
        assert_eq!(retry_after, None);

        // blocked for a reason waiting cannot fix: a 500 with its own code and the reason
        let (problem, retry_after) = problem_for(&AppError::Provisioning {
            kind: "coder",
            source: ProvisionError::Blocked {
                reason: orch_ports::BlockedReason::NameConflict,
            },
        });
        assert_eq!(problem.status, 500);
        assert_eq!(problem.code.as_deref(), Some("agent_blocked"));
        assert_eq!(
            problem.detail.as_deref(),
            Some("your coder agent is blocked: NameConflict")
        );
        assert_eq!(retry_after, None);
    }

    #[test]
    fn sharing_refusals_carry_the_codes_a_client_acts_on() {
        use orch_app::SharingMode;
        for (error, status, code) in [
            (AppError::SharingDisabled, 403, "sharing_disabled"),
            (
                AppError::AllowanceSpent {
                    limit: 10,
                    used: 12,
                },
                403,
                "allowance_spent",
            ),
            (
                AppError::OverCap {
                    cap: SharingMode::Internal,
                },
                409,
                "over_cap",
            ),
            (
                AppError::Signup(orch_app::SignupRefusal::Closed),
                403,
                "signup_closed",
            ),
            (
                AppError::Signup(orch_app::SignupRefusal::Unproven),
                403,
                "verification_required",
            ),
            (
                AppError::Block(orch_app::BlockRefusal::Blocked),
                403,
                "person_blocked",
            ),
            (
                AppError::Limits(orch_app::LimitsRefusal::Disabled),
                404,
                "limits_disabled",
            ),
            (AppError::NotShared, 409, "not_shared"),
            (AppError::FileErased, 410, "file_erased"),
            (
                AppError::ThreadActive(orch_core::NotDeletable::Active(ThreadState::Working)),
                409,
                "thread_active",
            ),
            (
                AppError::ThreadActive(orch_core::NotDeletable::AskRunning),
                409,
                "thread_active",
            ),
        ] {
            let (problem, retry) = problem_for(&error);
            assert_eq!(
                (problem.status, problem.code.as_deref()),
                (status, Some(code))
            );
            assert_eq!(retry, None);
        }
        // a store of profile assignments that cannot answer is 503 and asks the client to retry
        let (problem, retry) = problem_for(&AppError::Limits(orch_app::LimitsRefusal::Unavailable));
        assert_eq!(
            (problem.status, problem.code.as_deref(), retry),
            (503, Some("limits_unavailable"), Some(5))
        );
        // the cap is named, a secret never is
        let (problem, _) = problem_for(&AppError::OverCap {
            cap: SharingMode::Internal,
        });
        assert_eq!(
            problem.detail.as_deref(),
            Some("this deployment shares at most internal")
        );
    }
}

#[cfg(test)]
mod model_key_problem_tests {
    use super::*;
    use orch_app::ModelKeyRefusal as R;
    use orch_ports::KeyCheckFailure;

    #[test]
    fn an_invitation_to_a_coder_is_a_409_with_its_own_code() {
        let (problem, retry) = cloud_agent_problem(&orch_app::CloudAgentRefusal::NotShareable);
        assert_eq!((problem.status, retry), (409, None));
        assert_eq!(problem.code.as_deref(), Some("cloud_agent_not_shareable"));
    }

    /// The in-process call of a procedure drops headers, so the `Retry-After` of the problem is read here, where it
    /// is made.
    #[test]
    fn a_person_over_the_limit_is_told_when_to_ask_again() {
        let (problem, retry) = model_key_problem(&R::RateLimited {
            retry_after_secs: 1_234,
        });
        assert_eq!(problem.status, 429);
        assert_eq!(problem.code.as_deref(), Some("model_key_rate_limited"));
        assert_eq!(retry, Some(1_234));
    }

    #[test]
    fn an_unavailable_service_is_a_503_with_retry_after_and_a_refused_key_is_a_422_with_no_wait() {
        let (problem, retry) = model_key_problem(&R::Unavailable);
        assert_eq!(
            (problem.status, retry),
            (503, Some(RETRY_AFTER_UNAVAILABLE))
        );
        let (problem, retry) = model_key_problem(&R::Refused(KeyCheckFailure::Quota));
        assert_eq!((problem.status, retry), (422, None));
        assert_eq!(
            problem.ext.as_ref().and_then(|e| e.class.as_deref()),
            Some("refused")
        );
    }
}
