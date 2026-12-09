//! The client of the pooler end-to-end, `deploy/chart/tests/pooler-e2e/pooler-e2e.sh`, step 5.
//!
//! The script cannot read CBOR, so this is the one client of the scenario. It is a first-party
//! client: it speaks the generated SDK (`orch-sdk`) with compact field keys, which the wire sends
//! as CBOR (a procedure's answer) and as a CBOR sequence (the run's stream). It never sends JSON.
//! The export is a procedure too (`exportThread`, ADR 0133): a stream of file frames.
//!
//! One command is one call and its assertions. A failed assertion prints the reason on stderr and
//! exits 1, so the script stops where the old `curl | jq -e` did. The environment names the
//! orchestrator (`POOLER_E2E_URL`) and the person's token (`POOLER_E2E_TOKEN`); the token is never
//! printed.
//!
//! ```text
//! pooler-e2e-client me
//! pooler-e2e-client run AGENT THREAD RUN MESSAGE TEXT
//! pooler-e2e-client state THREAD            prints the thread's state
//! pooler-e2e-client rename THREAD TITLE     patches the title and asserts the answer
//! pooler-e2e-client title THREAD            prints the thread's title
//! pooler-e2e-client list THREAD TITLE       asserts the list holds the thread with the title
//! pooler-e2e-client export THREAD TEXT      asserts the export holds the text as a string
//! ```

use std::sync::Arc;
use std::time::Duration;

pub use orch_sdk::Url;
use orch_sdk::{
    AuthorizationRequest, CborCodec, ClientConfig, ClientError, CratestackClient,
    RequestAuthorizer, chat,
};
use serde_json::{Value, json};

/// The identity this scenario signs in as (the mock issuer's `user` parameter).
const PERSON: &str = "dev@example.com";

/// How long the run's stream may stay open: the mock agent completes at once.
const RUN_BUDGET: Duration = Duration::from_secs(60);

/// Why a call or an assertion failed.
pub type Fail = String;

/// What the SDK adds to every call: the headers that sign the person in.
struct Headers(Vec<(String, String)>);

#[async_trait::async_trait]
impl RequestAuthorizer for Headers {
    async fn authorize(
        &self,
        _request: &AuthorizationRequest,
    ) -> Result<Vec<(String, String)>, ClientError> {
        Ok(self.0.clone())
    }
}

/// The header that carries a bearer token: `[("authorization", "Bearer <token>")]`.
#[must_use]
pub fn bearer(token: &str) -> Vec<(String, String)> {
    vec![("authorization".to_owned(), format!("Bearer {token}"))]
}

fn arg(args: &[String], at: usize, what: &str) -> Result<String, Fail> {
    args.get(at)
        .cloned()
        .ok_or_else(|| format!("missing argument {what}"))
}

/// Whether `needle` is a string anywhere in `value`, as the old `[.. | strings] | any(. == $t)`.
fn holds_string(value: &Value, needle: &str) -> bool {
    match value {
        Value::String(s) => s == needle,
        Value::Array(items) => items.iter().any(|v| holds_string(v, needle)),
        Value::Object(map) => map.values().any(|v| holds_string(v, needle)),
        _ => false,
    }
}

async fn thread_of(client: &chat::client::Client, thread: &str) -> Result<chat::Thread, Fail> {
    client
        .procedures()
        .get_thread(&chat::procedures::get_thread::Args {
            threadId: thread.to_owned(),
        })
        .await
        .map_err(|e| format!("getThread {thread}: {e}"))
}

/// Makes the call that `args` name (the first is the command) against the orchestrator at `base`,
/// signed in by `headers`, and asserts its answer. Returns what the command reports on stdout.
///
/// # Errors
/// The reason the call or one of its assertions failed.
pub async fn execute(
    args: &[String],
    base: Url,
    headers: Vec<(String, String)>,
) -> Result<String, Fail> {
    let command = arg(args, 0, "COMMAND")?;
    let runtime = CratestackClient::new(ClientConfig::new(base), CborCodec)
        .with_request_authorizer(Arc::new(Headers(headers.clone())));
    let client = chat::client::Client::with_compact_keys(runtime);
    let procedures = client.procedures();
    let out = match command.as_str() {
        "me" => {
            let me = procedures
                .get_me(&chat::procedures::get_me::Args {})
                .await
                .map_err(|e| format!("getMe: {e}"))?;
            if me.user != PERSON || !me.roles.iter().any(|r| r == "user") {
                return Err(format!(
                    "getMe is not {PERSON} with the role user: user {:?}, roles {:?}",
                    me.user, me.roles
                ));
            }
            format!("getMe: {PERSON}, role user")
        }
        "run" => {
            let (agent, thread, run, msg, text) = (
                arg(args, 1, "AGENT")?,
                arg(args, 2, "THREAD")?,
                arg(args, 3, "RUN")?,
                arg(args, 4, "MESSAGE")?,
                arg(args, 5, "TEXT")?,
            );
            let input = json!({
                "threadId": thread, "runId": run, "state": {}, "tools": [], "context": [],
                "messages": [{"id": msg, "role": "user", "content": text}],
                "forwardedProps": {},
            });
            let mut frames = procedures
                .run_agent(&chat::procedures::run_agent::Args {
                    agentId: agent.clone(),
                    body: serde_json::from_value(input)
                        .map_err(|e| format!("the run's input is not an object: {e}"))?,
                    promptUserSignature: None,
                })
                .await
                .map_err(|e| format!("runAgent {agent}: {e}"))?;
            let mut types = Vec::new();
            let finished = tokio::time::timeout(RUN_BUDGET, async {
                while let Some(item) = frames.recv().await {
                    let frame = item.map_err(|e| format!("the run's stream failed: {e}"))?;
                    let event = frame
                        .event
                        .as_ref()
                        .and_then(|e| serde_json::to_value(e).ok());
                    if let Some(kind) = event
                        .as_ref()
                        .and_then(|e| e.get("type"))
                        .and_then(Value::as_str)
                    {
                        types.push(kind.to_owned());
                        if kind == "RUN_FINISHED" {
                            return Ok(true);
                        }
                        if kind == "RUN_ERROR" {
                            return Err(format!("the run failed: {event:?}"));
                        }
                    }
                }
                Ok::<bool, Fail>(false)
            })
            .await
            .map_err(|_| format!("the run did not end in {RUN_BUDGET:?} (events: {types:?})"))??;
            if !finished {
                return Err(format!(
                    "the run did not finish (no RUN_FINISHED in its stream; events: {types:?})"
                ));
            }
            format!("runAgent {agent}: thread {thread}, RUN_FINISHED after {types:?}")
        }
        "state" => {
            let thread = thread_of(&client, &arg(args, 1, "THREAD")?).await?;
            let state = serde_json::to_value(thread.state)
                .map_err(|e| format!("the state does not write: {e}"))?;
            state.as_str().unwrap_or("unknown").to_owned()
        }
        "rename" => {
            let (thread, title) = (arg(args, 1, "THREAD")?, arg(args, 2, "TITLE")?);
            let patched = procedures
                .patch_thread(&chat::procedures::patch_thread::Args {
                    threadId: thread.clone(),
                    body: chat::ThreadPatch {
                        title: Some(title.clone()),
                        description: None,
                        model: None,
                        reasoningEffort: None,
                    },
                })
                .await
                .map_err(|e| format!("patchThread {thread}: {e}"))?;
            if patched.title != title {
                return Err(format!("patchThread {thread} did not return the new title"));
            }
            format!("patchThread {thread}: {title}")
        }
        "title" => thread_of(&client, &arg(args, 1, "THREAD")?).await?.title,
        "list" => {
            let (thread, title) = (arg(args, 1, "THREAD")?, arg(args, 2, "TITLE")?);
            let mut listing = procedures
                .list_threads(&chat::procedures::list_threads::Args {
                    limit: None,
                    before: None,
                    branches: None,
                    order: None,
                    archived: None,
                })
                .await
                .map_err(|e| format!("listThreads: {e}"))?;
            let mut found = false;
            while let Some(item) = listing.recv().await {
                let item = item.map_err(|e| format!("listThreads: {e}"))?;
                found |= item.id == thread && item.title == title;
            }
            if !found {
                return Err(format!(
                    "listThreads does not list {thread} with its new title"
                ));
            }
            format!("listThreads holds {thread} with the new title")
        }
        "export" => {
            let (thread, text) = (arg(args, 1, "THREAD")?, arg(args, 2, "TEXT")?);
            // A file is a stream of frames (ADR 0133): the head, then the pieces of the JSON document.
            let mut frames = procedures
                .export_thread(&chat::procedures::export_thread::Args {
                    threadId: thread.clone(),
                    webRevision: None,
                })
                .await
                .map_err(|e| format!("exportThread {thread}: {e}"))?;
            let mut bytes: Vec<u8> = Vec::new();
            let mut opened = false;
            tokio::time::timeout(Duration::from_secs(40), async {
                while let Some(item) = frames.recv().await {
                    let frame = item.map_err(|e| format!("the export's stream failed: {e}"))?;
                    match frame.kind {
                        chat::FileFrameKind::head => opened = true,
                        chat::FileFrameKind::data => {
                            bytes.extend(frame.data.unwrap_or_default());
                        }
                        chat::FileFrameKind::redirect => {
                            return Err("the export answered a redirect".to_owned());
                        }
                    }
                }
                Ok::<(), Fail>(())
            })
            .await
            .map_err(|_| "the export did not end in 40s".to_owned())??;
            if !opened {
                return Err("the export's stream had no head".to_owned());
            }
            let document: Value = serde_json::from_slice(&bytes)
                .map_err(|e| format!("the export is not a document: {e}"))?;
            if !holds_string(&document, &text) {
                return Err("the thread's export does not hold the person's message".to_owned());
            }
            format!("the export of {thread} holds the person's message")
        }
        other => return Err(format!("unknown command {other}")),
    };
    Ok(out)
}
