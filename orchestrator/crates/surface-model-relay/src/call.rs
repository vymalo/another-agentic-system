//! The body of a call: what the relay reads and changes of it, and nothing more
//! (`docs/api/model-relay-v1/call.md`).

use std::collections::BTreeMap;

use bytes::Bytes;
use orch_core::ModelId;
use serde::Serialize as _;
use serde_json::value::{RawValue, to_raw_value};
use serde_json::{Map, Value};

use crate::error::Refusal;

/// Members with which a gateway lets a caller choose another model, another address or another
/// credential than the ones in its request. The deployment chooses all three and the person's pick
/// binds, so a call with one is refused rather than sent without it.
///
/// Compared without case, because a gateway may read names so. What a gateway may take beside these is
/// not known here: the gateway is the operator's, and must not let a caller choose (unverified for any).
const REFUSED: [&str; 26] = [
    "models",
    "fallbacks",
    "context_window_fallbacks",
    "route",
    "provider",
    "api_base",
    "base_url",
    "api_key",
    "api_version",
    "extra_headers",
    "extra_body",
    "content_policy_fallbacks",
    "custom_llm_provider",
    "headers",
    "litellm_params",
    "model_list",
    "organization",
    "plugins",
    "preset",
    "transforms",
    "user_config",
    "vertex_credentials",
    "vertex_location",
    "vertex_project",
    // a search the endpoint makes: an address the agent's own network rules never see
    "web_search_options",
    "web_search",
];

/// The kinds of tool a call may offer: ones the agent runs. Any other is run by the endpoint, at an
/// address the call may name.
const TOOLS: [&str; 2] = ["function", "custom"];

/// The members the relay reads.
const READ: [&str; 4] = ["model", "stream", "stream_options", "tools"];

/// The most output tokens a call can be charged for by estimate, whatever its `max_tokens` says.
const MAX_ESTIMATED_OUTPUT: u64 = 1 << 20;

/// A call as the agent sent it: every member kept as the bytes it was written with.
#[derive(Debug)]
pub(crate) struct Call {
    members: BTreeMap<String, Box<RawValue>>,
    /// The model it names, when it names one.
    pub(crate) model: Option<String>,
    /// It asks for a stream.
    pub(crate) stream: bool,
    /// The most output it allows, bounded: what it is charged when nothing says what it cost.
    pub(crate) max_output: Option<u64>,
}

impl Call {
    /// Reads `body`: a JSON object whose `model` is a string and whose `stream` is a boolean, when
    /// it has them. A member written twice counts as its last value, and is sent once.
    pub(crate) fn read(body: &[u8]) -> Result<Call, Refusal> {
        let members: BTreeMap<String, Box<RawValue>> = serde_json::from_slice(body)
            .map_err(|_| Refusal::InvalidRequest("the body must be a JSON object"))?;
        let refused = |name: &String| {
            let name = name.to_ascii_lowercase();
            REFUSED.contains(&name.as_str())
        };
        if members.keys().any(refused) {
            return Err(Refusal::InvalidRequest(
                "the orchestrator chooses the model and its endpoint: name a model of /v1/models in `model` only",
            ));
        }
        // two readers of one body must not take two members for `model`
        if members.keys().any(|name| {
            READ.iter()
                .any(|r| name != r && name.eq_ignore_ascii_case(r))
        }) {
            return Err(Refusal::InvalidRequest(
                "`model`, `stream`, `stream_options` and `tools` are written in lower case",
            ));
        }
        if let Some(tools) = members.get("tools") {
            check_tools(tools)?;
        }
        let read = |name: &str| members.get(name).map(|raw| raw.get());
        let model = match read("model") {
            None | Some("null") => None,
            Some(raw) => Some(
                serde_json::from_str(raw)
                    .map_err(|_| Refusal::InvalidRequest("`model` must be a string"))?,
            ),
        };
        let stream = match read("stream") {
            None | Some("null" | "false") => false,
            Some("true") => true,
            Some(_) => return Err(Refusal::InvalidRequest("`stream` must be a boolean")),
        };
        let max_output = ["max_completion_tokens", "max_tokens"]
            .iter()
            .find_map(|name| serde_json::from_str::<u64>(read(name)?).ok())
            .map(|n| n.min(MAX_ESTIMATED_OUTPUT));
        Ok(Call {
            members,
            model,
            stream,
            max_output,
        })
    }

    /// The body that goes to the endpoint: `model` is `upstream`, and a stream is asked to say its
    /// usage. Every other member is the agent's, byte for byte.
    pub(crate) fn into_body(mut self, upstream: &str) -> Result<Bytes, Refusal> {
        let raw = |value: &Value| to_raw_value(value).map_err(|_| Refusal::Unavailable);
        self.members
            .insert("model".to_owned(), raw(&Value::from(upstream))?);
        if self.stream {
            let mut options: Map<String, Value> = match self.members.get("stream_options") {
                None => Map::new(),
                Some(given) => serde_json::from_str::<Option<_>>(given.get())
                    .map_err(|_| Refusal::InvalidRequest("`stream_options` must be an object"))?
                    .unwrap_or_default(),
            };
            options.insert("include_usage".to_owned(), Value::Bool(true));
            self.members
                .insert("stream_options".to_owned(), raw(&Value::Object(options))?);
        }
        let mut out = Vec::new();
        self.members
            .serialize(&mut serde_json::Serializer::new(&mut out))
            .map_err(|_| Refusal::Unavailable)?;
        Ok(out.into())
    }
}

/// Refuses a tool the endpoint would run itself.
fn check_tools(tools: &RawValue) -> Result<(), Refusal> {
    /// `type` once: serde refuses a member written twice, which two readers could read differently.
    #[derive(serde::Deserialize)]
    struct Kind {
        #[serde(rename = "type")]
        kind: String,
    }
    let refused = Refusal::InvalidRequest(
        "`tools` must be a list of tools of the type `function` or `custom`",
    );
    let Some(tools) =
        serde_json::from_str::<Option<Vec<Box<RawValue>>>>(tools.get()).map_err(|_| refused)?
    else {
        return Ok(());
    };
    for tool in tools {
        let names: BTreeMap<String, serde::de::IgnoredAny> =
            serde_json::from_str(tool.get()).map_err(|_| refused)?;
        let kind: Kind = serde_json::from_str(tool.get()).map_err(|_| refused)?;
        let twice = names
            .keys()
            .any(|name| name != "type" && name.eq_ignore_ascii_case("type"));
        if twice || !TOOLS.contains(&kind.kind.as_str()) {
            return Err(refused);
        }
    }
    Ok(())
}

/// The answer of `GET /v1/models`: the ids the token allows, and nothing of what serves them.
pub(crate) fn models(ids: &[ModelId]) -> Value {
    let data: Vec<Value> = ids
        .iter()
        .map(|id| {
            serde_json::json!({"id": id.as_str(), "object": "model", "owned_by": "orchestrator"})
        })
        .collect();
    serde_json::json!({"object": "list", "data": data})
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sent(body: &str) -> String {
        let bytes = Call::read(body.as_bytes())
            .unwrap()
            .into_body("up/x")
            .unwrap();
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    #[test]
    fn only_the_model_changes_and_every_other_member_keeps_its_bytes() {
        let out = sent(
            r#"{"model":"deep","temperature":1.50,"messages":[ {"role":"tool","content":"é\u00e9"} ],"x_new":{"b":1,"a":1e2}}"#,
        );
        assert_eq!(
            out,
            r#"{"messages":[ {"role":"tool","content":"é\u00e9"} ],"model":"up/x","temperature":1.50,"x_new":{"b":1,"a":1e2}}"#
        );
    }

    #[test]
    fn a_stream_is_asked_for_its_usage_and_keeps_its_other_options() {
        let value = |body: &str| serde_json::from_str::<Value>(&sent(body)).unwrap();
        for (given, options) in [
            (json!({"stream": true}), json!({"include_usage": true})),
            (
                json!({"stream": true, "stream_options": null}),
                json!({"include_usage": true}),
            ),
            (
                json!({"stream": true, "stream_options": {"include_usage": false, "x": 1}}),
                json!({"include_usage": true, "x": 1}),
            ),
        ] {
            assert_eq!(value(&given.to_string())["stream_options"], options);
        }
        assert_eq!(value("{}"), json!({"model": "up/x"}));
    }

    /// Two readers of one body could take two different members of one name for it.
    #[test]
    fn a_member_written_twice_is_sent_once_as_it_was_read() {
        let body = r#"{"model":"fast","model":"deep","stream":true,"stream":false}"#;
        let call = Call::read(body.as_bytes()).unwrap();
        assert_eq!(call.model.as_deref(), Some("deep"));
        assert!(!call.stream);
        assert_eq!(sent(body), r#"{"model":"up/x","stream":false}"#);
        // spelled with an escape it is the same member
        let escaped = "{\"model\":\"fast\",\"mode\\u006c\":\"deep\"}";
        assert_eq!(sent(escaped), r#"{"model":"up/x"}"#);
    }

    #[test]
    fn what_is_not_a_call_is_refused() {
        for bad in [
            "",
            "[]",
            "\"x\"",
            "{\"model\":1}",
            "{\"model\":[\"a\"]}",
            "{\"stream\":\"yes\"}",
            "{\"stream\":1}",
            "{} {}",
            "{\"models\":[\"other\"]}",
            "{\"fallbacks\":null}",
            "{\"api_base\":\"http://x.example\"}",
            "{\"Fallbacks\":[]}",
            "{\"Model\":\"x\"}",
            "{\"web_search_options\":{}}",
            "{\"tools\":{}}",
            "{\"tools\":[{\"function\":{}}]}",
            "{\"tools\":[{\"type\":\"mcp\",\"server_url\":\"http://x.example\"}]}",
            "{\"tools\":[{\"type\":\"mcp\",\"type\":\"function\"}]}",
            "{\"tools\":[{\"Type\":\"mcp\",\"type\":\"function\"}]}",
        ] {
            let error = Call::read(bad.as_bytes()).unwrap_err();
            assert_eq!(error.code(), "invalid_request", "{bad}");
        }
        let options = Call::read(br#"{"stream":true,"stream_options":3}"#).unwrap();
        assert_eq!(
            options.into_body("x").unwrap_err().code(),
            "invalid_request"
        );
    }

    #[test]
    fn the_tools_an_agent_runs_pass() {
        for tools in [
            "null",
            "[]",
            r#"[{"type":"function","function":{"name":"f"}},{"type":"custom"}]"#,
        ] {
            let body = format!("{{\"tools\":{tools}}}");
            assert!(sent(&body).contains(tools), "{tools}");
        }
    }

    #[test]
    fn the_most_output_is_bounded_and_a_number_that_is_not_one_is_none() {
        let max = |body: &str| Call::read(body.as_bytes()).unwrap().max_output;
        assert_eq!(max(r#"{"max_tokens":50}"#), Some(50));
        assert_eq!(
            max(r#"{"max_tokens":50,"max_completion_tokens":7}"#),
            Some(7)
        );
        assert_eq!(max(r#"{"max_tokens":18446744073709551615}"#), Some(1 << 20));
        assert_eq!(max(r#"{"max_tokens":-1}"#), None);
        assert_eq!(max("{}"), None);
    }
}
