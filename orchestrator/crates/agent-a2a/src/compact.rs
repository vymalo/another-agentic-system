//! The compact signed wire to the agents that are ours (ADR 0126, `wire: compact`).
//!
//! [`CompactTransport`] is an [`a2a_client::Transport`] over the generated client of adam-rs's
//! `a2a.cstack` (`adam_a2a::rpc::client`): each A2A method is the procedure of the same name on
//! `POST <agent>/rpc/procedure.<name>`, signed in process with the orchestrator's own leaf
//! ([`orch_leaf::Signing`]), so the rest of this crate (the stream mapper, the extensions, the
//! errors) is the one the standard wire uses. A call is made for one person: **every input carries
//! `caller` (`sub`, `device`, `kind` of the edge's stamp), `thread` and `iat` (now), and the person's
//! signed prompt as `envelope` (`user`, `binding`, and the message's `content` and `forwardedProps`) when the
//! message has one**. A transport with no valid leaf sends
//! nothing, and a call made for nobody (no [`PersonStamp`]) is not sent either.
//!
//! The extensions of a call (`ServiceParams`, `A2A-Extensions` on the other wires) are the input's
//! `extensions`. No bearer is sent: the signature is the credential.

use std::sync::Arc;

use a2a::{
    A2AError, AgentCard, CancelTaskRequest, GetExtendedAgentCardRequest,
    GetTaskPushNotificationConfigRequest, GetTaskRequest, ListTaskPushNotificationConfigsRequest,
    ListTaskPushNotificationConfigsResponse, ListTasksRequest, ListTasksResponse,
    SVC_PARAM_EXTENSIONS, SendMessageRequest, SendMessageResponse, StreamResponse,
    SubscribeToTaskRequest, Task, TaskPushNotificationConfig, error_code,
};
use a2a_client::{ServiceParams, Transport};
use adam_a2a::rpc::client::schema::{self, procedures};
use adam_a2a::rpc::convert;
use adam_a2a::signed::{SigningTransport, client};
use cratestack::client_rust::RpcClientError as ClientError;
use futures::stream::BoxStream;
use orch_leaf::Signing;
use orch_ports::{PersonStamp, SendRequest};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

/// The kind a call names when the edge saw none (a message that did not come through it).
const UNKNOWN_KIND: &str = "unknown";

/// The person's own signed prompt as the input's `envelope`: `user` and `binding`, byte for byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PersonEnvelope {
    user: String,
    binding: String,
    /// The AG-UI message's `content` and the run's `forwardedProps`, verbatim: the agent recomputes `p` from them.
    content: Value,
    forwarded_props: Option<Value>,
}

impl PersonEnvelope {
    /// The envelope of a request's signed prompt, when it has a binding and the message it covers (an agent
    /// is never sent an envelope alone, nor one it cannot recompute `p` from).
    pub(crate) fn of(req: &SendRequest) -> Option<Self> {
        let signed = req.signed_prompt.as_ref()?;
        let binding = signed.binding.as_ref()?;
        let content = signed.content.clone()?;
        Some(PersonEnvelope {
            user: signed.envelope.as_str().to_owned(),
            binding: binding.as_str().to_owned(),
            content,
            forwarded_props: signed.forwarded_props.clone(),
        })
    }
}

/// The transport of one call, or of the calls of one operation, made for one person.
pub(crate) struct CompactTransport {
    client: schema::client::Client,
    person: PersonStamp,
    envelope: Option<PersonEnvelope>,
}

impl CompactTransport {
    /// A transport to the agent served at `base`, signing with `signing`, for `person`.
    ///
    /// # Errors
    /// An [`A2AError`] when `base` is not a URL.
    pub(crate) fn new(
        base: &str,
        signing: &Signing,
        http: reqwest::Client,
        person: PersonStamp,
        envelope: Option<PersonEnvelope>,
    ) -> Result<Self, A2AError> {
        let mut base = base.trim().to_owned();
        if !base.ends_with('/') {
            base.push('/');
        }
        let base = base.parse().map_err(|_| {
            A2AError::new(
                error_code::INVALID_REQUEST,
                "the agent's address is not a URL",
            )
        })?;
        Ok(CompactTransport {
            client: client(
                base,
                SigningTransport::new(Arc::clone(signing.holder()), http),
            ),
            person,
            envelope,
        })
    }

    /// The five members every input starts with, bar `extensions`.
    fn call(&self, params: &ServiceParams) -> Map<String, Value> {
        let mut call = Map::new();
        call.insert(
            "caller".to_owned(),
            json!({
                "sub": self.person.sub,
                "device": self.person.device.as_deref().unwrap_or_default(),
                "kind": self.person.kind.as_deref().unwrap_or(UNKNOWN_KIND),
            }),
        );
        call.insert("thread".to_owned(), json!(self.person.thread.to_string()));
        call.insert("iat".to_owned(), json!(jiff::Timestamp::now().as_second()));
        if let Some(envelope) = &self.envelope {
            let mut value = json!({
                "user": envelope.user,
                "binding": envelope.binding,
                "content": envelope.content,
            });
            if let (Some(props), Some(map)) = (&envelope.forwarded_props, value.as_object_mut()) {
                map.insert("forwardedProps".to_owned(), props.clone());
            }
            call.insert("envelope".to_owned(), value);
        }
        let extensions = params
            .get(SVC_PARAM_EXTENSIONS)
            .cloned()
            .unwrap_or_default();
        call.insert("extensions".to_owned(), json!(extensions));
        call
    }

    /// The input of a procedure: the A2A request with the call's members in it.
    fn input<S: DeserializeOwned>(
        &self,
        params: &ServiceParams,
        request: &impl Serialize,
    ) -> Result<S, A2AError> {
        convert::input(request, self.call(params)).map_err(invalid)
    }
}

/// The arguments of a procedure, made of its input (the generated client takes `{ args: <input> }`).
fn args_of<A: DeserializeOwned>(input: &impl Serialize) -> Result<A, A2AError> {
    let value = serde_json::to_value(input)
        .map_err(|e| A2AError::new(error_code::INVALID_PARAMS, e.to_string()))?;
    serde_json::from_value(json!({ "args": value }))
        .map_err(|e| A2AError::new(error_code::INVALID_PARAMS, e.to_string()))
}

fn invalid(e: convert::ConvertError) -> A2AError {
    A2AError::new(error_code::INVALID_PARAMS, e.to_string())
}

fn unmapped(e: convert::ConvertError) -> A2AError {
    A2AError::new(error_code::INTERNAL_ERROR, e.to_string())
}

/// What a failed call means in the SDK's own terms, so that [`crate::errors::classify`] reads it as it reads
/// the standard wire's. The status class of a refusal follows the A2A code the agent had (`not found` for an
/// unknown task, `conflict` for a task that cannot be cancelled or an operation it does not support, `bad
/// request` for the rest of the client's mistakes), and a call that never got an answer says so in the words
/// of a transport failure. `method` is the A2A method that was called.
fn refused(method: &str, e: ClientError) -> A2AError {
    match e {
        ClientError::Remote(remote) => {
            let (status, message) = (remote.status, remote.body.message);
            let code = match status.as_u16() {
                404 => error_code::TASK_NOT_FOUND,
                409 if method == "CancelTask" => error_code::TASK_NOT_CANCELABLE,
                409 => error_code::UNSUPPORTED_OPERATION,
                400 | 413 | 415 | 422 => error_code::INVALID_PARAMS,
                // the bare-HTTP spellings the classifier knows: a refusal of who the orchestrator is, a
                // slow-down, an outage
                401 | 403 | 408 | 429 | 500..=599 => {
                    return A2AError::new(
                        error_code::INTERNAL_ERROR,
                        format!(
                            "HTTP {} {}",
                            status.as_u16(),
                            status.canonical_reason().unwrap_or("")
                        ),
                    );
                }
                _ => error_code::INTERNAL_ERROR,
            };
            A2AError::new(code, message)
        }
        ClientError::Transport(_) | ClientError::HttpTransport(_) | ClientError::Envelope(_) => {
            A2AError::new(
                error_code::INTERNAL_ERROR,
                "HTTP request failed: the agent could not be reached or the call could not be signed",
            )
        }
        other => A2AError::new(
            error_code::INTERNAL_ERROR,
            format!("the agent's answer is not what the procedure says: {other}"),
        ),
    }
}

fn unsupported(what: &str) -> A2AError {
    A2AError::new(
        error_code::UNSUPPORTED_OPERATION,
        format!("{what} is not used by the orchestrator on the compact wire"),
    )
}

/// The stream of a `@stream` procedure (a receiver of decoded items), as the SDK's stream of events.
fn events(
    rx: tokio::sync::mpsc::Receiver<Result<schema::StreamEvent, ClientError>>,
) -> BoxStream<'static, Result<StreamResponse, A2AError>> {
    Box::pin(futures::stream::unfold(rx, |mut rx| async move {
        let item = rx.recv().await?;
        let item = match item {
            Ok(event) => convert::to_a2a::<StreamResponse>(&event).map_err(unmapped),
            Err(e) => Err(refused("stream", e)),
        };
        Some((item, rx))
    }))
}

#[async_trait::async_trait]
impl Transport for CompactTransport {
    async fn send_message(
        &self,
        params: &ServiceParams,
        req: &SendMessageRequest,
    ) -> Result<SendMessageResponse, A2AError> {
        let input: schema::SendMessageInput = self.input(params, req)?;
        let args: procedures::send_message::Args = args_of(&input)?;
        let result = self
            .client
            .procedures()
            .send_message(&args)
            .await
            .map_err(|e| refused("SendMessage", e))?;
        convert::to_a2a(&result).map_err(unmapped)
    }

    async fn send_streaming_message(
        &self,
        params: &ServiceParams,
        req: &SendMessageRequest,
    ) -> Result<BoxStream<'static, Result<StreamResponse, A2AError>>, A2AError> {
        let input: schema::SendMessageInput = self.input(params, req)?;
        let args: procedures::send_streaming_message::Args = args_of(&input)?;
        let rx = self
            .client
            .procedures()
            .send_streaming_message(&args)
            .await
            .map_err(|e| refused("SendStreamingMessage", e))?;
        Ok(events(rx))
    }

    async fn get_task(
        &self,
        params: &ServiceParams,
        req: &GetTaskRequest,
    ) -> Result<Task, A2AError> {
        let input: schema::GetTaskInput = self.input(params, req)?;
        let args: procedures::get_task::Args = args_of(&input)?;
        let result = self
            .client
            .procedures()
            .get_task(&args)
            .await
            .map_err(|e| refused("GetTask", e))?;
        convert::to_a2a(&result).map_err(unmapped)
    }

    async fn list_tasks(
        &self,
        params: &ServiceParams,
        req: &ListTasksRequest,
    ) -> Result<ListTasksResponse, A2AError> {
        let input: schema::ListTasksInput = self.input(params, req)?;
        let args: procedures::list_tasks::Args = args_of(&input)?;
        let result = self
            .client
            .procedures()
            .list_tasks(&args)
            .await
            .map_err(|e| refused("ListTasks", e))?;
        convert::to_a2a(&result).map_err(unmapped)
    }

    async fn cancel_task(
        &self,
        params: &ServiceParams,
        req: &CancelTaskRequest,
    ) -> Result<Task, A2AError> {
        let input: schema::CancelTaskInput = self.input(params, req)?;
        let args: procedures::cancel_task::Args = args_of(&input)?;
        let result = self
            .client
            .procedures()
            .cancel_task(&args)
            .await
            .map_err(|e| refused("CancelTask", e))?;
        convert::to_a2a(&result).map_err(unmapped)
    }

    async fn subscribe_to_task(
        &self,
        params: &ServiceParams,
        req: &SubscribeToTaskRequest,
    ) -> Result<BoxStream<'static, Result<StreamResponse, A2AError>>, A2AError> {
        let input: schema::SubscribeToTaskInput = self.input(params, req)?;
        let args: procedures::subscribe_to_task::Args = args_of(&input)?;
        let rx = self
            .client
            .procedures()
            .subscribe_to_task(&args)
            .await
            .map_err(|e| refused("SubscribeToTask", e))?;
        Ok(events(rx))
    }

    async fn create_push_config(
        &self,
        _params: &ServiceParams,
        _req: &TaskPushNotificationConfig,
    ) -> Result<TaskPushNotificationConfig, A2AError> {
        Err(unsupported("a push notification config"))
    }

    async fn get_push_config(
        &self,
        _params: &ServiceParams,
        _req: &GetTaskPushNotificationConfigRequest,
    ) -> Result<TaskPushNotificationConfig, A2AError> {
        Err(unsupported("a push notification config"))
    }

    async fn list_push_configs(
        &self,
        _params: &ServiceParams,
        _req: &ListTaskPushNotificationConfigsRequest,
    ) -> Result<ListTaskPushNotificationConfigsResponse, A2AError> {
        Err(unsupported("a push notification config"))
    }

    async fn delete_push_config(
        &self,
        _params: &ServiceParams,
        _req: &a2a::DeleteTaskPushNotificationConfigRequest,
    ) -> Result<(), A2AError> {
        Err(unsupported("a push notification config"))
    }

    async fn get_extended_agent_card(
        &self,
        _params: &ServiceParams,
        _req: &GetExtendedAgentCardRequest,
    ) -> Result<AgentCard, A2AError> {
        Err(unsupported("the extended agent card"))
    }

    async fn destroy(&self) -> Result<(), A2AError> {
        Ok(())
    }
}
