//! A mock push service: an in-process HTTP server that behaves as RFC 8030 describes, checks what a
//! push service may check (the VAPID token, the headers), and opens the message as the device would.
//!
//! Every key here is *test-only*: the device's and the sender's are the ones the RFCs publish, and
//! the VAPID key is one that the tests generate.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::IntoResponse;
use axum::routing::post;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use orch_cell::Cell;
use orch_core::{NotifyClass, ThreadId};
use orch_ports::testkit::notifications::{PushOutcome, PushSenderFixture};
use orch_ports::{DeviceAddress, NotificationId, Push, PushKind};
use orch_push_webpush::{Vapid, WebPushSender, device, topic};
use p256::SecretKey;
use p256::ecdsa::signature::Verifier as _;
use p256::ecdsa::{Signature, VerifyingKey};

/// RFC 8291 Appendix A, user agent private key (*test-only*).
pub const UA_PRIVATE: &str = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
/// RFC 8291 Appendix A, user agent public key (*test-only*).
pub const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
/// RFC 8291 Appendix A, authentication secret (*test-only*).
pub const AUTH: &str = "BTBZMqHH6r4Tts7J_aSIgg";
pub const SUBJECT: &str = "mailto:ops@example.test";

pub fn b64(text: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(text).unwrap()
}

/// What the service answers for a path.
#[derive(Clone)]
pub enum Behaviour {
    Outcome(PushOutcome),
    Status(u16, Option<&'static str>),
}

/// What the service saw of one request.
#[derive(Clone, Debug)]
pub struct Seen {
    pub headers: HashMap<String, String>,
    pub plaintext: serde_json::Value,
    pub push: Push,
}

#[derive(Default)]
struct State_ {
    behaviour: HashMap<String, Behaviour>,
    /// The VAPID audience a path expects, where it is not `AUDIENCE` (a distributor's origin).
    audience: HashMap<String, String>,
    accepted: HashMap<String, Vec<Seen>>,
    requests: usize,
}

#[derive(Clone)]
struct Shared {
    state: Arc<Cell<State_>>,
    vapid_public: Arc<VerifyingKey>,
}

pub struct Mock {
    pub origin: String,
    state: Arc<Cell<State_>>,
    pub vapid_public: String,
}

fn path_of(address: &DeviceAddress) -> String {
    let url = url::Url::parse(address.primary()).unwrap();
    url.path().to_owned()
}

impl Mock {
    pub async fn start(vapid: &Vapid) -> Mock {
        let state = Arc::new(Cell::new(State_::default()));
        let public = b64(vapid.public_key());
        let shared = Shared {
            state: Arc::clone(&state),
            vapid_public: Arc::new(VerifyingKey::from_sec1_bytes(&public).unwrap()),
        };
        let app = Router::new()
            .route("/{*path}", post(handle))
            .with_state(shared);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        Mock {
            origin,
            state,
            vapid_public: vapid.public_key().to_owned(),
        }
    }

    pub fn behave(&self, address: &DeviceAddress, behaviour: Behaviour) {
        let path = path_of(address);
        self.state.with(|s| {
            s.behaviour.insert(path, behaviour);
        });
    }

    /// The VAPID audience (RFC 8292 section 2: the origin of the endpoint) the mock demands for
    /// this address. Without a call, it is `AUDIENCE`.
    pub fn expect_audience(&self, address: &DeviceAddress, audience: &str) {
        let path = path_of(address);
        self.state.with(|s| {
            s.audience.insert(path, audience.to_owned());
        });
    }

    pub fn accepted(&self, address: &DeviceAddress) -> Vec<Seen> {
        let path = path_of(address);
        self.state
            .read(|s| s.accepted.get(&path).cloned().unwrap_or_default())
    }

    pub fn requests(&self) -> usize {
        self.state.read(|s| s.requests)
    }
}

const AUDIENCE: &str = "https://push.example.test";

fn verify_vapid(shared: &Shared, value: &str, audience: &str) -> Result<(), String> {
    let rest = value.strip_prefix("vapid ").ok_or("scheme")?;
    let (t, k) = rest.split_once(", k=").ok_or("shape")?;
    let t = t.strip_prefix("t=").ok_or("t")?;
    if URL_SAFE_NO_PAD.decode(k).map_err(|e| e.to_string())?
        != shared.vapid_public.to_sec1_point(false).as_bytes()
    {
        return Err("k is not the sender's key".into());
    }
    let (signing_input, signature) = t.rsplit_once('.').ok_or("jwt")?;
    let signature = Signature::from_slice(&b64(signature)).map_err(|e| e.to_string())?;
    shared
        .vapid_public
        .verify(signing_input.as_bytes(), &signature)
        .map_err(|_| "signature")?;
    let (header, claims) = signing_input.split_once('.').ok_or("jwt")?;
    let header: serde_json::Value = serde_json::from_slice(&b64(header)).unwrap();
    if header["alg"] != "ES256" || header["typ"] != "JWT" {
        return Err("header".into());
    }
    let claims: serde_json::Value = serde_json::from_slice(&b64(claims)).unwrap();
    let now = jiff::Timestamp::now().as_second();
    let exp = claims["exp"].as_i64().ok_or("exp")?;
    if claims["aud"] != audience || claims["sub"] != SUBJECT || exp <= now || exp > now + 24 * 3600
    {
        return Err(format!("claims {claims}"));
    }
    Ok(())
}

async fn handle(
    State(shared): State<Shared>,
    Path(path): Path<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> impl IntoResponse {
    let path = format!("/{path}");
    let (behaviour, audience) = shared.state.with(|s| {
        s.requests += 1;
        (
            s.behaviour.get(&path).cloned(),
            s.audience
                .get(&path)
                .cloned()
                .unwrap_or_else(|| AUDIENCE.to_owned()),
        )
    });
    let respond = |status: u16, retry: Option<String>| {
        let mut out = HeaderMap::new();
        if let Some(retry) = retry {
            out.insert(header::RETRY_AFTER, retry.parse().unwrap());
        }
        (StatusCode::from_u16(status).unwrap(), out, String::new())
    };
    match behaviour {
        None => respond(404, None),
        Some(Behaviour::Status(status, retry)) => respond(status, retry.map(str::to_owned)),
        Some(Behaviour::Outcome(PushOutcome::Gone)) => respond(410, None),
        Some(Behaviour::Outcome(PushOutcome::Refuses)) => respond(400, None),
        Some(Behaviour::Outcome(PushOutcome::Busy { retry_after })) => {
            respond(503, retry_after.map(|d| d.as_secs().to_string()))
        }
        Some(Behaviour::Outcome(PushOutcome::Accepts)) => {
            let text = |name: &str| headers.get(name).map(|v| v.to_str().unwrap().to_owned());
            let checks = (|| -> Result<Seen, String> {
                if text("content-encoding").as_deref() != Some("aes128gcm") {
                    return Err("content-encoding".into());
                }
                verify_vapid(
                    &shared,
                    &text("authorization").ok_or("no authorization")?,
                    &audience,
                )?;
                let ttl: u64 = text("ttl").ok_or("no ttl")?.parse().map_err(|_| "ttl")?;
                let urgency = text("urgency").ok_or("no urgency")?;
                if !["very-low", "low", "normal", "high"].contains(&urgency.as_str()) {
                    return Err("urgency".into());
                }
                let secret = SecretKey::from_slice(&b64(UA_PRIVATE)).unwrap();
                let auth: [u8; 16] = b64(AUTH).try_into().unwrap();
                let plain = device::decrypt(&secret, &auth, &body).map_err(|e| e.to_string())?;
                let json: serde_json::Value =
                    serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
                // a push holds these members and no others: no word of the thread
                let allowed = ["v", "id", "kind", "thread", "count"];
                if json
                    .as_object()
                    .ok_or("not an object")?
                    .keys()
                    .any(|k| !allowed.contains(&k.as_str()))
                {
                    return Err("an unexpected member".into());
                }
                let id =
                    NotificationId(json["id"].as_str().ok_or("id")?.parse().map_err(|_| "id")?);
                let kind = match json["kind"].as_str().ok_or("kind")? {
                    "needs_you" => PushKind::NeedsYou,
                    "done" => PushKind::Done,
                    "failed" => PushKind::Failed,
                    "pull_request" => PushKind::PullRequest,
                    "idle" => PushKind::Idle,
                    "test" => PushKind::Test,
                    _ => return Err("kind".into()),
                };
                let thread = json
                    .get("thread")
                    .map(|t| {
                        t.as_str()
                            .ok_or("thread")?
                            .parse()
                            .map(ThreadId)
                            .map_err(|_| "thread")
                    })
                    .transpose()?;
                let collapse = match (text("topic"), thread) {
                    (Some(topic_header), Some(thread)) => {
                        [NotifyClass::NeedsYou, NotifyClass::Done]
                            .into_iter()
                            .find(|class| {
                                topic(&auth, thread, *class).as_deref()
                                    == Some(topic_header.as_str())
                            })
                    }
                    (None, _) => None,
                    (Some(_), None) => return Err("a topic with no thread".into()),
                };
                if text("topic").is_some() && collapse.is_none() {
                    return Err("a topic that is not the keyed hash".into());
                }
                let push = Push {
                    id,
                    kind,
                    thread,
                    count: json["count"].as_u64().ok_or("count")? as u32,
                    collapse,
                    ttl: Duration::from_secs(ttl),
                };
                let seen_headers = headers
                    .iter()
                    .filter(|(k, _)| k.as_str() != "authorization")
                    .map(|(k, v)| (k.as_str().to_owned(), v.to_str().unwrap().to_owned()))
                    .collect();
                Ok(Seen {
                    headers: seen_headers,
                    plaintext: json,
                    push,
                })
            })();
            match checks {
                Ok(seen) => {
                    shared
                        .state
                        .with(|s| s.accepted.entry(path).or_default().push(seen));
                    respond(201, None)
                }
                Err(why) => {
                    eprintln!("mock push service refuses: {why}");
                    respond(400, None)
                }
            }
        }
    }
}

pub struct Fixture {
    pub sender: WebPushSender,
    pub mock: Mock,
}

pub async fn fixture() -> Fixture {
    let vapid = Vapid::generate(SUBJECT).unwrap();
    let mock = Mock::start(&vapid).await;
    let sender = WebPushSender::new(vapid, orch_ports::EgressPolicy::new())
        .unwrap()
        .with_test_origin(&mock.origin);
    Fixture { sender, mock }
}

impl PushSenderFixture for Fixture {
    type Sender = WebPushSender;

    fn sender(&self) -> &WebPushSender {
        &self.sender
    }

    fn script(&self, address: &DeviceAddress, outcome: PushOutcome) {
        self.mock.behave(address, Behaviour::Outcome(outcome));
    }

    fn delivered(&self, address: &DeviceAddress) -> Vec<Push> {
        self.mock
            .accepted(address)
            .into_iter()
            .map(|s| s.push)
            .collect()
    }
}
