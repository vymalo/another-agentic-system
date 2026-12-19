//! The role of a cloud agent and what GitHub's calls do (a Kombi's kind and its GitHub-call setting): the words on the
//! wire, the defaults of a form that names neither, and a stored form that reads as it always did.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{CloudAgentForm, CloudAgentRole, GithubCall};
use serde_json::json;

fn stored() -> serde_json::Value {
    json!({
        "kind": "folder",
        "title": "T",
        "description": "One line",
        "instructions": "You help.\n",
        "model": "m1",
    })
}

#[test]
fn a_form_that_names_neither_is_a_cloud_agent_and_read_only() {
    // a row written before the fields existed, and a client that predates them
    let form: CloudAgentForm = serde_json::from_value(stored()).unwrap();
    assert_eq!(form.role(), CloudAgentRole::Agent);
    assert_eq!(form.github_call(), GithubCall::ReadOnly);
    assert_eq!(form.role, None);
    assert_eq!(form.github_call, None);
}

#[test]
fn the_words_on_the_wire_are_closed() {
    let mut body = stored();
    body["role"] = json!("assistant");
    body["githubCall"] = json!("chat");
    let form: CloudAgentForm = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(form.role(), CloudAgentRole::Assistant);
    assert_eq!(form.github_call(), GithubCall::Chat);

    body["githubCall"] = json!("read_only");
    body["role"] = json!("agent");
    let form: CloudAgentForm = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(form.role(), CloudAgentRole::Agent);
    assert_eq!(form.github_call(), GithubCall::ReadOnly);

    body["role"] = json!("coach");
    assert!(serde_json::from_value::<CloudAgentForm>(body.clone()).is_err());
    body["role"] = json!("agent");
    body["githubCall"] = json!("loud");
    assert!(serde_json::from_value::<CloudAgentForm>(body).is_err());
}

#[test]
fn a_form_with_the_defaults_writes_no_new_key() {
    // so a replica that predates the fields still reads the row of a person who never set them
    let form: CloudAgentForm = serde_json::from_value(stored()).unwrap();
    let written = serde_json::to_value(&form).unwrap();
    assert!(written.get("role").is_none(), "{written}");
    assert!(written.get("githubCall").is_none(), "{written}");

    let mut set = form;
    set.role = Some(CloudAgentRole::Assistant);
    set.github_call = Some(GithubCall::Chat);
    let written = serde_json::to_value(&set).unwrap();
    assert_eq!(written["role"], "assistant");
    assert_eq!(written["githubCall"], "chat");
}

#[test]
fn each_word_reads_back() {
    for role in CloudAgentRole::ALL {
        assert_eq!(CloudAgentRole::parse(role.as_str()), Some(role));
    }
    for call in GithubCall::ALL {
        assert_eq!(GithubCall::parse(call.as_str()), Some(call));
    }
    assert_eq!(CloudAgentRole::default(), CloudAgentRole::Agent);
    assert_eq!(GithubCall::default(), GithubCall::ReadOnly);
}
