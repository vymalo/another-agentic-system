//! The person's identity on the A2A client side (`identity/v1`, ADR 0064, ADR 0008,
//! `docs/api/person-v1.md`): what the card says, and what the message carries.
//!
//! The adapter signs the assertion **when it sends**, from the non-secret
//! [`IdentityGrant`](orch_core::IdentityGrant) on the request, and only when all three hold: the
//! card read for this very call lists `identity/v1` with `params` that are well formed (exact URI,
//! fail closed), the request belongs to a thread (the verifier's does not), and the adapter has an
//! issuer ([`A2aConfig::identity`](crate::A2aConfig::identity)). The agent then reads, under the
//! extension's URI in the message metadata, `{assertion, expiresAt}`, and the URI is activated in
//! `A2A-Extensions` and `message.extensions`. A card that does not list it, or lists it badly, is
//! sent the plain message the agent has always taken. A message of a project is given an assertion
//! only when the card also says `project: true`: any other agent is told of no person there. What the run may do with
//! the agent's memory of the person goes only to a card that says `memory: true`.
//!
//! **`required: true` on the card is the agent saying it fails closed without a person.** Then a
//! message of a thread that cannot carry the assertion (no signing key, or a grant that cannot be
//! minted) is **not sent**: [`AgentError::NotSent`], never a plain message. With `required: false`
//! the message goes plain, with a warning, and the agent decides.
//!
//! The assertion goes into the message and nowhere else: not into the event log, the outbox or a
//! log line (the request carries only the grant, and [`Assertion`] prints `[redacted]`).

use std::collections::BTreeSet;

use a2a::AgentCard;
use orch_core::{IDENTITY_EXTENSION, IdentityClaim, IdentityGrant};
use orch_identity::{IdentityIssuer, MintError};
use orch_ports::{AgentError, SendRequest};
use serde_json::{Value, json};

/// What the card says under `identity/v1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdentityListing {
    /// The card does not list the exact URI.
    Absent,
    /// The card lists it with `params` that cannot be read (a `claims` that is not a list of known
    /// claims): the extension is not used, as for every extension with parameters.
    Malformed,
    /// The card lists it well formed.
    Listed {
        /// The entry's own `required`: the agent fails closed without a person.
        required: bool,
        /// The claims the agent wants beyond the pseudonym (`params.claims`), a closed list.
        claims: BTreeSet<IdentityClaim>,
        /// The agent reads the `project` claim (`params.project` is `true`).
        project: bool,
        /// The agent reads the `memory` claim (`params.memory` is `true`). Any other is not sent it: it would refuse the
        /// assertion.
        memory: bool,
    },
}

/// What the card says under `identity/v1`: [`IdentityListing::Absent`] when it does not list the
/// URI exactly, [`IdentityListing::Malformed`] when `params.claims` is not a list of known claims or
/// `params.project` or `params.memory` is not a boolean, else the offer. `params` may be absent: the agent wants the pseudonym only.
pub fn identity_from_card(card: &AgentCard) -> IdentityListing {
    let Some(entry) = card
        .capabilities
        .extensions
        .iter()
        .flatten()
        .find(|e| e.uri == IDENTITY_EXTENSION)
    else {
        return IdentityListing::Absent;
    };
    let claims = match entry.params.as_ref().and_then(|p| p.get("claims")) {
        None => Some(BTreeSet::new()),
        Some(Value::Array(names)) => names
            .iter()
            .map(|n| n.as_str().and_then(IdentityClaim::parse))
            .collect::<Option<BTreeSet<_>>>(),
        Some(_) => None,
    };
    // not a word of `claims`: an orchestrator that does not know the word would take the card for a
    // malformed one
    let reads = |claim: &str| match entry.params.as_ref().and_then(|p| p.get(claim)) {
        None => Some(false),
        Some(value) => value.as_bool(),
    };
    match (claims, reads("project"), reads("memory")) {
        (Some(claims), Some(project), Some(memory)) => IdentityListing::Listed {
            required: entry.required == Some(true),
            claims,
            project,
            memory,
        },
        _ => IdentityListing::Malformed,
    }
}

/// Whether the agent reads the `project` claim: any other holds nothing of a project.
pub(crate) fn reads_project(listing: &IdentityListing) -> bool {
    matches!(listing, IdentityListing::Listed { project: true, .. })
}

/// The entry of a message, `{assertion, expiresAt}`, of `grant` for the agent at `audience`.
///
/// # Errors
/// [`MintError`] for a grant that is never minted.
pub(crate) fn signed(
    issuer: &IdentityIssuer,
    grant: &IdentityGrant,
    audience: &str,
    message_id: &str,
    with_links: bool,
    now: jiff::Timestamp,
) -> Result<Value, MintError> {
    let assertion = issuer.assertion(grant, audience, message_id, with_links, now)?;
    Ok(json!({
        "assertion": assertion.expose(),
        "expiresAt": assertion.expires_at.to_string(),
    }))
}

/// The value of the extension's key in the message metadata, `{assertion, expiresAt}`; `Ok(None)`
/// when the message carries none.
///
/// # Errors
/// [`AgentError::NotSent`] when the card says `required`, the message belongs to a thread and the
/// assertion cannot be made: nothing is sent.
pub(crate) fn identity_metadata(
    issuer: Option<&IdentityIssuer>,
    req: &SendRequest,
    listing: &IdentityListing,
    audience: &str,
    now: jiff::Timestamp,
) -> Result<Option<Value>, AgentError> {
    let IdentityListing::Listed {
        required,
        claims,
        project,
        memory,
    } = listing
    else {
        return Ok(None);
    };
    // the verifier, a child session's start: not messages of the person's thread
    if req.thread_tools.is_none() && req.identity.is_none() {
        return Ok(None);
    }
    let Some(grant) = req.identity.as_ref() else {
        return skip(*required, "no assertion is configured");
    };
    let Some(issuer) = issuer else {
        return skip(*required, "no signing key is configured");
    };
    // with the assertion and no word of the project, the agent would use the person's own memory in a
    // chat that others read
    if grant.project.is_some() && !project {
        return skip(
            *required,
            "the agent does not read the project of a message",
        );
    }
    let grant = match grant.memory {
        Some(_) if !memory => &grant.clone().with_memory(None),
        _ => grant,
    };
    match signed(
        issuer,
        grant,
        audience,
        &req.message_id,
        claims.contains(&IdentityClaim::Github),
        now,
    ) {
        Ok(entry) => Ok(Some(entry)),
        Err(error) => {
            tracing::error!(
                thread = %grant.thread,
                agent = %grant.agent,
                %error,
                "no identity assertion could be minted"
            );
            skip(*required, &error.to_string())
        }
    }
}

/// A message that cannot carry the assertion: refused when the card says `required`, else sent
/// plain with a warning (`reason` holds no key and no person).
fn skip(required: bool, reason: &str) -> Result<Option<Value>, AgentError> {
    if required {
        Err(AgentError::not_sent(format!(
            "the message was not sent: the agent requires identity/v1 and none could be made ({reason})"
        )))
    } else {
        tracing::warn!(
            reason,
            "sending without identity/v1: the card does not require it"
        );
        Ok(None)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::collections::HashMap;
    use std::time::Duration;

    use a2a::{AgentCapabilities, AgentExtension};
    use orch_core::{
        AgentId, IdentityGrant, LinkClaim, PersonMemory, ProjectClaim, ProjectId, ProjectMemory,
        ProjectRole, ThreadId, ToolsGrant, UserId,
    };
    use orch_identity::{IdentityKeys, SigningKey, SubjectKey};
    use orch_ports::{AgentEndpoint, SendContent};
    use secrecy::SecretString;

    use super::*;

    fn card_with(extensions: Vec<AgentExtension>) -> AgentCard {
        AgentCard {
            name: "a".into(),
            description: "d".into(),
            version: "1".into(),
            supported_interfaces: vec![],
            capabilities: AgentCapabilities {
                extensions: Some(extensions),
                ..AgentCapabilities::default()
            },
            default_input_modes: vec![],
            default_output_modes: vec![],
            skills: vec![],
            provider: None,
            documentation_url: None,
            icon_url: None,
            security_schemes: None,
            security_requirements: None,
            signatures: None,
        }
    }

    fn entry(uri: &str, required: bool, params: Option<Value>) -> AgentExtension {
        AgentExtension {
            uri: uri.to_owned(),
            description: None,
            required: Some(required),
            params: params.and_then(|p| match p {
                Value::Object(map) => Some(map.into_iter().collect::<HashMap<_, _>>()),
                _ => None,
            }),
        }
    }

    fn listing(required: bool, params: Option<Value>) -> IdentityListing {
        identity_from_card(&card_with(vec![entry(
            IDENTITY_EXTENSION,
            required,
            params,
        )]))
    }

    fn issuer() -> IdentityIssuer {
        IdentityIssuer::new(
            IdentityKeys::new(SigningKey::from_seed("k1", &[3; 32]).unwrap(), Vec::new()).unwrap(),
            SubjectKey::new(SecretString::from("test-only-subject-key-0123456789abcdef")).unwrap(),
            "http://orchestrator:8080",
            Duration::from_secs(300),
        )
        .unwrap()
    }

    fn thread() -> ThreadId {
        ThreadId(uuid::Uuid::nil())
    }

    fn request(identity: Option<IdentityGrant>, thread_tools: bool) -> SendRequest {
        SendRequest {
            endpoint: AgentEndpoint::a2a(AgentId::new("coder"), "http://coder/card", None),
            message_id: "m".to_owned(),
            context_id: None,
            task_id: None,
            reference_task_ids: Vec::new(),
            content: SendContent::Text("go".to_owned()),
            attachments: Vec::new(),
            data: Vec::new(),
            files: Vec::new(),
            release: None,
            ui_catalog: None,
            thread_tools: thread_tools
                .then(|| ToolsGrant::main(thread(), 1, AgentId::new("coder"))),
            history: None,
            steer: false,
            mentions: Vec::new(),
            tier: None,
            tier_cap: None,
            network: orch_core::NetworkPin::default(),
            locale: None,
            pick: None,
            signed_prompt: None,
            identity,
            person: None,
            model_relay: None,
        }
    }

    fn grant() -> IdentityGrant {
        IdentityGrant::main(
            thread(),
            1,
            AgentId::new("coder"),
            UserId::new("ada@example.test"),
        )
    }

    fn now() -> jiff::Timestamp {
        jiff::Timestamp::from_second(1_800_000_000).unwrap()
    }

    #[test]
    fn the_card_is_read_from_the_exact_uri_with_well_formed_params() {
        assert_eq!(
            listing(false, None),
            IdentityListing::Listed {
                required: false,
                claims: BTreeSet::new(),
                project: false,
                memory: false,
            }
        );
        assert_eq!(
            listing(true, Some(json!({"claims": ["github"]}))),
            IdentityListing::Listed {
                required: true,
                claims: BTreeSet::from([IdentityClaim::Github]),
                project: false,
                memory: false,
            }
        );
        assert_eq!(
            listing(false, Some(json!({"project": true}))),
            IdentityListing::Listed {
                required: false,
                claims: BTreeSet::new(),
                project: true,
                memory: false,
            }
        );
        assert!(matches!(
            listing(false, Some(json!({"memory": true}))),
            IdentityListing::Listed { memory: true, .. }
        ));
        assert_eq!(
            identity_from_card(&card_with(vec![])),
            IdentityListing::Absent
        );
        // a near miss of the URI is another extension
        let near = "https://agents.vymalo.com/a2a/extensions/identity/v2";
        assert_eq!(
            identity_from_card(&card_with(vec![entry(near, true, None)])),
            IdentityListing::Absent
        );
        // `person/v1` was the ADR's first name, and is not this extension
        let old = "https://agents.vymalo.com/a2a/extensions/person/v1";
        assert_eq!(
            identity_from_card(&card_with(vec![entry(old, true, None)])),
            IdentityListing::Absent
        );
    }

    #[test]
    fn a_card_that_lists_it_badly_offers_nothing() {
        for params in [
            json!({"claims": "github"}),
            json!({"claims": ["gitlab"]}),
            json!({"claims": ["github", 3]}),
            json!({"claims": {"github": true}}),
            json!({"claims": null}),
            json!({"project": "yes"}),
            json!({"memory": "write"}),
            json!({"claims": ["github"], "project": null}),
        ] {
            assert_eq!(
                listing(true, Some(params.clone())),
                IdentityListing::Malformed,
                "{params}"
            );
        }
    }

    #[test]
    fn a_listed_card_gets_the_assertion_and_one_that_lists_nothing_gets_none() {
        let req = request(Some(grant()), true);
        let listed = listing(false, Some(json!({"claims": ["github"]})));
        let value = identity_metadata(Some(&issuer()), &req, &listed, "http://coder/card", now())
            .unwrap()
            .unwrap();
        assert!(value["assertion"].as_str().unwrap().matches('.').count() == 2);
        assert_eq!(value["expiresAt"], "2027-01-15T08:05:00Z");
        for other in [IdentityListing::Absent, IdentityListing::Malformed] {
            assert!(
                identity_metadata(Some(&issuer()), &req, &other, "http://coder/card", now())
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn the_links_ride_only_when_the_card_asks_for_them() {
        let req = request(
            Some(grant().with_github(Some(LinkClaim::Linked {
                id: 1,
                login: "octocat".to_owned(),
            }))),
            true,
        );
        let claims_of = |listing: &IdentityListing| {
            let value =
                identity_metadata(Some(&issuer()), &req, listing, "http://coder/card", now())
                    .unwrap()
                    .unwrap();
            let token = value["assertion"].as_str().unwrap().to_owned();
            let body = token.split('.').nth(1).unwrap().to_owned();
            let bytes =
                base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, body)
                    .unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()
        };
        assert!(
            claims_of(&listing(false, Some(json!({"claims": ["github"]}))))["links"].is_object()
        );
        assert!(claims_of(&listing(false, None)).get("links").is_none());
    }

    #[test]
    fn what_a_run_may_do_with_the_memory_is_told_only_to_an_agent_that_reads_it() {
        let req = request(Some(grant().with_memory(Some(PersonMemory::Read))), true);
        let told = |params: Option<Value>| {
            let listing = listing(true, params);
            let value =
                identity_metadata(Some(&issuer()), &req, &listing, "http://coder/card", now())
                    .unwrap()
                    .unwrap();
            let token = value["assertion"].as_str().unwrap().to_owned();
            let body = token.split('.').nth(1).unwrap().to_owned();
            let bytes =
                base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, body)
                    .unwrap();
            serde_json::from_slice::<Value>(&bytes).unwrap()
        };
        assert_eq!(told(Some(json!({"memory": true})))["memory"], "read");
        // any other would refuse a claim it does not know: it gets the person, as before
        for params in [None, Some(json!({"memory": false}))] {
            let claims = told(params);
            assert!(claims.get("memory").is_none());
            assert!(claims["sub"].is_string());
        }
    }

    #[test]
    fn a_message_of_a_project_names_no_person_to_an_agent_that_does_not_read_the_project() {
        let project = ProjectClaim {
            id: ProjectId(uuid::Uuid::nil()),
            role: ProjectRole::Member,
            memory: Some(ProjectMemory::Read),
        };
        let req = request(Some(grant().with_project(Some(project))), true);
        let send = |listing: &IdentityListing| {
            identity_metadata(Some(&issuer()), &req, listing, "http://coder/card", now())
        };
        let told = send(&listing(true, Some(json!({"project": true}))))
            .unwrap()
            .unwrap();
        let body = told["assertion"]
            .as_str()
            .unwrap()
            .split('.')
            .nth(1)
            .unwrap()
            .to_owned();
        let bytes = base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, body)
            .unwrap();
        let claims: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            claims["project"],
            json!({"id": uuid::Uuid::nil(), "role": "member", "memory": "read"})
        );
        // nothing of the person, and a card that needs a person is sent nothing
        for params in [None, Some(json!({"project": false}))] {
            assert!(send(&listing(false, params.clone())).unwrap().is_none());
            assert!(matches!(
                send(&listing(true, params)),
                Err(AgentError::NotSent { .. })
            ));
        }
    }

    #[test]
    fn a_message_that_is_not_a_threads_is_sent_plain_even_to_a_required_card() {
        // the verifier: no thread tools, no grant
        let req = request(None, false);
        assert!(
            identity_metadata(
                Some(&issuer()),
                &req,
                &listing(true, None),
                "http://coder/card",
                now()
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn a_required_card_refuses_a_message_that_cannot_carry_the_assertion() {
        let required = listing(true, None);
        let optional = listing(false, None);
        // no signing key
        let req = request(Some(grant()), true);
        let err = identity_metadata(None, &req, &required, "http://coder/card", now()).unwrap_err();
        assert!(matches!(err, AgentError::NotSent { .. }), "{err}");
        assert!(
            identity_metadata(None, &req, &optional, "http://coder/card", now())
                .unwrap()
                .is_none()
        );
        // a thread's message with no grant: the deployment configures no assertion
        let req = request(None, true);
        assert!(matches!(
            identity_metadata(Some(&issuer()), &req, &required, "http://coder/card", now()),
            Err(AgentError::NotSent { .. })
        ));
        assert!(
            identity_metadata(Some(&issuer()), &req, &optional, "http://coder/card", now())
                .unwrap()
                .is_none()
        );
        // a grant whose fields disagree is never minted
        let mut bad = grant();
        bad.depth = 3;
        let req = request(Some(bad), true);
        assert!(matches!(
            identity_metadata(Some(&issuer()), &req, &required, "http://coder/card", now()),
            Err(AgentError::NotSent { .. })
        ));
        // the refusal says nothing of the person or a key
        let shown = identity_metadata(
            None,
            &request(Some(grant()), true),
            &required,
            "http://coder/card",
            now(),
        )
        .unwrap_err()
        .to_string();
        assert!(!shown.contains("ada@example.test"), "{shown}");
    }
}
