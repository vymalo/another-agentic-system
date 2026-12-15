//! The handlers behind the procedures of a person's own push devices (ADR 0077, slice N3b), over
//! [`orch_app::App`]. The procedures are the API (`listMyDevices`, `registerDevice`, `deleteDevice`, ADR 0133:
//! procedures, not REST); these routes are the implementation they forward to, unmounted like every other
//! handler of the chat API.
//!
//! | Route | Procedure | Needs | Success |
//! |---|---|---|---|
//! | `GET /api/me/devices` | `listMyDevices` | `thread.read` | 200 `{devices: [{id, channel, platform, label, createdAt, lastPushAt?}]}` |
//! | `POST /api/me/devices` | `registerDevice` | `thread.read` | 201 `{id}` |
//! | `DELETE /api/me/devices/{deviceId}` | `deleteDevice` | `thread.read` | 204 |
//! | `POST /api/me/devices/{deviceId}/test` | `sendTestPush` | `thread.read` | 202 |
//! | `GET`, `PUT /api/me/notification-settings` | `getNotificationSettings`, `putNotificationSettings` | `thread.read` | 200 `{level, language}` |
//! | `GET /api/me/notifications/{notificationId}` | `getNotification` | `thread.read` | 200 `{id, kind, thread, count, at}` |
//! | `GET`, `PUT /api/threads/{threadId}/notifications` | `getThreadNotifications`, `putThreadNotifications` | `thread.read` | 200 `{level}` |
//!
//! **No answer carries an address**, and no request is echoed: the body of a registration holds an endpoint and
//! two keys, so it is read without serde's messages (which would quote a value), an unknown member is refused
//! without naming it, and every refusal of the body is a fixed sentence. The request logging records the method
//! and the path, never a body. Every answer is `no-store`.

use std::sync::Arc;

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use orch_app::{DeviceRefusal, DeviceRegistration, DeviceSubscription};
use orch_ports::{
    Channel, Device, DeviceId, NotificationId, Platform, Ports, Principal, notify_kind_word,
};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::ApiState;
use crate::links::{no_store, to_the_end};
use crate::problem::{ApiError, Problem};
use crate::user_tools::SecretBody;

type ApiResult<T> = Result<T, ApiError>;

/// Contract `DeviceView`: what a person sees of a device. Never an endpoint, a key, a token or a topic.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DeviceView<'a> {
    id: String,
    channel: &'static str,
    platform: &'static str,
    label: &'a str,
    created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_push_at: Option<String>,
}

impl<'a> DeviceView<'a> {
    fn of(device: &'a Device) -> Self {
        DeviceView {
            id: device.id.to_string(),
            channel: device.channel.as_str(),
            platform: device.platform.as_str(),
            label: device.label.as_str(),
            created_at: device.created_at.to_string(),
            last_push_at: device.last_push_at.map(|t| t.to_string()),
        }
    }
}

#[derive(Serialize)]
struct Listed<'a> {
    devices: Vec<DeviceView<'a>>,
}

#[derive(Serialize)]
struct Registered {
    id: String,
}

/// `GET /api/me/devices` (`listMyDevices`): the caller's own devices, oldest first.
pub(crate) async fn list<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let devices = state.app.my_devices(&principal).await?;
    Ok(no_store(
        StatusCode::OK,
        Listed {
            devices: devices.iter().map(DeviceView::of).collect(),
        },
    ))
}

/// `POST /api/me/devices` (`registerDevice`): 201 `{id}`. The same address again is the same device (the id
/// kept, 201 as well: the caller gets the id either way). 404 `notifications_disabled`, 409
/// `too_many_devices`, 422 `invalid_endpoint` or `channel_unavailable`, 503 `notifications_unavailable`.
pub(crate) async fn register<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(body): SecretBody,
) -> ApiResult<Response> {
    let request = parse_registration(body)?;
    let app = Arc::clone(&state.app);
    // two writes (the row, the seal), so a client that hangs up cannot leave one without the other
    let registered =
        to_the_end(async move { app.register_device(&principal, request).await }).await?;
    Ok(no_store(
        StatusCode::CREATED,
        Registered {
            id: registered.device.id.to_string(),
        },
    ))
}

/// `DELETE /api/me/devices/{deviceId}` (`deleteDevice`): 204. A device of another person, one that never was
/// and an id that is not one are the same 404.
pub(crate) async fn delete<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let id = uuid::Uuid::parse_str(&id)
        .map(DeviceId)
        .map_err(|_| orch_app::AppError::NotFound)?;
    let app = Arc::clone(&state.app);
    to_the_end(async move { app.remove_device(&principal, id).await }).await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// Contract `NotificationSettings`: the person's level and the language of the fixed text.
#[derive(Serialize)]
struct SettingsView {
    level: &'static str,
    language: String,
}

/// Contract `ThreadNotification`: the thread's own level, or `inherit`.
#[derive(Serialize)]
struct ThreadView {
    level: &'static str,
}

/// How many test pushes a person may send: a burst of five, and one more every 12 seconds, in this process.
pub(crate) const TEST_PUSH_LIMITS: crate::AuthorizeLimits = crate::AuthorizeLimits {
    burst: 5,
    refill: std::time::Duration::from_secs(12),
};

/// `POST /api/me/devices/{deviceId}/test` (`sendTestPush`): one push of kind `test` to the caller's device, in
/// one try. 202 when the push service accepted it. Limited per person: 429 `rate_limited` with `Retry-After`,
/// before anything else is looked at. 404 `notifications_disabled`, or for a device that is not the caller's;
/// 409 `no_sealed_address`, `device_gone` or `push_refused`; 422 `channel_unavailable`; 503
/// `push_unavailable`.
pub(crate) async fn test<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    if let Err(limited) = state.test_push.admit(&principal.user) {
        let mut response = Problem::new(
            StatusCode::TOO_MANY_REQUESTS,
            "too many test pushes: try again shortly",
        )
        .with_code("rate_limited")
        .into_response();
        let headers = response.headers_mut();
        headers.insert(
            header::RETRY_AFTER,
            HeaderValue::from(limited.retry_after_secs),
        );
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return Ok(response);
    }
    let id = uuid::Uuid::parse_str(&id)
        .map(DeviceId)
        .map_err(|_| orch_app::AppError::NotFound)?;
    let app = Arc::clone(&state.app);
    // a push that was handed over and a device that was dropped must not be undone by a hung-up client
    to_the_end(async move { app.test_device(&principal, id).await }).await?;
    let mut response = StatusCode::ACCEPTED.into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// `GET /api/me/notification-settings` (`getNotificationSettings`): `{level, language}`; `all` and `en` until
/// the person changes them.
pub(crate) async fn get_settings<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
) -> ApiResult<Response> {
    let settings = state.app.notification_settings(&principal).await?;
    Ok(no_store(StatusCode::OK, settings_view(&settings)))
}

/// `PUT /api/me/notification-settings` (`putNotificationSettings`): body `{level, language?}`; the settings
/// now kept. 422 `invalid_level` or `invalid_language`.
pub(crate) async fn put_settings<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    only(&body, &["level", "language"])?;
    let level = required(&mut body, "level")?;
    let language = text(&mut body, "language")?;
    let settings = state
        .app
        .set_notification_settings(&principal, &level, language.as_deref())
        .await?;
    Ok(no_store(StatusCode::OK, settings_view(&settings)))
}

fn settings_view(settings: &orch_ports::NotificationSettings) -> SettingsView {
    SettingsView {
        level: settings.level.as_str(),
        language: settings.language.as_str().to_owned(),
    }
}

/// Contract `NotificationView`: what a push said, and nothing the thread says: no title, no word, no agent.
#[derive(Serialize)]
struct NotificationView {
    id: String,
    kind: &'static str,
    thread: String,
    count: u32,
    at: String,
}

/// `GET /api/me/notifications/{notificationId}` (`getNotification`): `{id, kind, thread, count, at}`. A
/// notification of another person, one that never was, one that expired and an id that is not one are the same
/// 404. 404 `notifications_disabled` on a deployment that sends no push.
pub(crate) async fn get_notification<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let id = uuid::Uuid::parse_str(&id)
        .map(NotificationId)
        .map_err(|_| orch_app::AppError::NotFound)?;
    let n = Box::pin(state.app.notification(&principal, id)).await?;
    Ok(no_store(
        StatusCode::OK,
        NotificationView {
            id: n.id.to_string(),
            kind: notify_kind_word(n.kind),
            thread: n.thread.0.to_string(),
            count: n.count,
            at: n.at.to_string(),
        },
    ))
}

/// `GET /api/threads/{threadId}/notifications` (`getThreadNotifications`): `{level}`; `inherit` until the
/// person sets one. A thread that is not the caller's is 404.
pub(crate) async fn get_thread<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(thread): Path<String>,
) -> ApiResult<Response> {
    let thread = crate::routes::parse_thread_id(&thread)?;
    let level = state.app.thread_notification(&principal, thread).await?;
    Ok(no_store(
        StatusCode::OK,
        ThreadView {
            level: level.as_str(),
        },
    ))
}

/// `PUT /api/threads/{threadId}/notifications` (`putThreadNotifications`): body `{level}`, one of `all`,
/// `needs_you`, `off` and `inherit`; the level now kept. 422 `invalid_level`.
pub(crate) async fn put_thread<P: Ports>(
    State(state): State<ApiState<P>>,
    Extension(principal): Extension<Principal>,
    Path(thread): Path<String>,
    SecretBody(mut body): SecretBody,
) -> ApiResult<Response> {
    let thread = crate::routes::parse_thread_id(&thread)?;
    only(&body, &["level"])?;
    let level = required(&mut body, "level")?;
    let level = state
        .app
        .set_thread_notification(&principal, thread, &level)
        .await?;
    Ok(no_store(
        StatusCode::OK,
        ThreadView {
            level: level.as_str(),
        },
    ))
}

// ---------------------------------------------------------------------------- the request

fn bad(sentence: &'static str) -> Problem {
    Problem::bad_request(sentence)
}

/// Refuses a member the request does not take, without naming it.
fn only(body: &Map<String, Value>, members: &[&str]) -> Result<(), Problem> {
    if body.keys().any(|k| !members.contains(&k.as_str())) {
        return Err(bad("the body has a member this request does not take"));
    }
    Ok(())
}

fn text(body: &mut Map<String, Value>, member: &str) -> Result<Option<String>, Problem> {
    match body.remove(member) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(bad("a member of the body is not text")),
    }
}

fn required(body: &mut Map<String, Value>, member: &'static str) -> Result<String, Problem> {
    text(body, member)?.ok_or_else(|| bad("a member the body needs is missing"))
}

fn object(
    body: &mut Map<String, Value>,
    member: &str,
) -> Result<Option<Map<String, Value>>, Problem> {
    match body.remove(member) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(members)) => Ok(Some(members)),
        Some(_) => Err(bad("a member of the body is not an object")),
    }
}

fn parse_registration(mut body: Map<String, Value>) -> Result<DeviceRegistration, Problem> {
    only(
        &body,
        &["channel", "platform", "label", "subscription", "token"],
    )?;
    let channel = Channel::parse(&required(&mut body, "channel")?)
        .ok_or_else(|| bad("`channel` is not one of webpush, unifiedpush, ntfy, apns"))?;
    let platform = Platform::parse(&required(&mut body, "platform")?)
        .ok_or_else(|| bad("`platform` is not one of web, android, ios, desktop"))?;
    let label = required(&mut body, "label")?;
    let subscription = match object(&mut body, "subscription")? {
        None => None,
        Some(mut sub) => {
            only(&sub, &["endpoint", "keys"])?;
            let endpoint = required(&mut sub, "endpoint")?;
            let mut keys = object(&mut sub, "keys")?
                .ok_or_else(|| bad("a member the body needs is missing"))?;
            only(&keys, &["p256dh", "auth"])?;
            Some(DeviceSubscription {
                endpoint,
                p256dh: required(&mut keys, "p256dh")?,
                auth: required(&mut keys, "auth")?,
            })
        }
    };
    let token = text(&mut body, "token")?;
    Ok(DeviceRegistration {
        channel,
        platform,
        label,
        subscription,
        token,
    })
}

// ---------------------------------------------------------------------------- the refusals

/// The problem a refusal about devices becomes, and its `Retry-After`. Every sentence is fixed: none holds an
/// address, a key or a label.
pub(crate) fn device_problem(refusal: &DeviceRefusal) -> (Problem, Option<u64>) {
    let (status, code, retry) = match refusal {
        DeviceRefusal::Disabled => (StatusCode::NOT_FOUND, Some("notifications_disabled"), None),
        DeviceRefusal::ChannelUnavailable => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("channel_unavailable"),
            None,
        ),
        DeviceRefusal::InvalidEndpoint => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("invalid_endpoint"),
            None,
        ),
        DeviceRefusal::TooManyDevices { .. } => {
            (StatusCode::CONFLICT, Some("too_many_devices"), None)
        }
        DeviceRefusal::Unavailable => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("notifications_unavailable"),
            Some(crate::problem::RETRY_AFTER_UNAVAILABLE),
        ),
        DeviceRefusal::InvalidLevel => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("invalid_level"),
            None,
        ),
        DeviceRefusal::InvalidLanguage => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("invalid_language"),
            None,
        ),
        DeviceRefusal::NoSealedAddress => (StatusCode::CONFLICT, Some("no_sealed_address"), None),
        DeviceRefusal::DeviceGone => (StatusCode::CONFLICT, Some("device_gone"), None),
        // 409 and not 502: a procedure turns a 5xx other than 503 and 504 into an internal error
        DeviceRefusal::PushRefused => (StatusCode::CONFLICT, Some("push_refused"), None),
        DeviceRefusal::PushBusy { retry_after_secs } => (
            StatusCode::SERVICE_UNAVAILABLE,
            Some("push_unavailable"),
            Some(retry_after_secs.unwrap_or(crate::problem::RETRY_AFTER_UNAVAILABLE)),
        ),
        // a refusal added later: a bug until it is mapped
        _ => (StatusCode::INTERNAL_SERVER_ERROR, None, None),
    };
    let problem = Problem::new(status, refusal.to_string());
    (
        match code {
            Some(code) => problem.with_code(code),
            None => problem,
        },
        retry,
    )
}
