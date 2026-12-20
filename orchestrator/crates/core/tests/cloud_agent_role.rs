//! The role of a cloud agent (an agent made from a template, or an assistant with one long chat): the words on the
//! wire, the default of a form that names none, a stored form that reads as it always did, and the removed
//! `githubCall` setting of release 0.52.0, which is read and dropped.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::{CloudAgentForm, CloudAgentRole};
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
fn a_form_that_names_no_role_is_a_cloud_agent() {
    // a row written before the field existed, and a client that predates it
    let form: CloudAgentForm = serde_json::from_value(stored()).unwrap();
    assert_eq!(form.role(), CloudAgentRole::Agent);
    assert_eq!(form.role, None);
}

#[test]
fn the_words_on_the_wire_are_closed() {
    let mut body = stored();
    body["role"] = json!("assistant");
    let form: CloudAgentForm = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(form.role(), CloudAgentRole::Assistant);

    body["role"] = json!("agent");
    let form: CloudAgentForm = serde_json::from_value(body.clone()).unwrap();
    assert_eq!(form.role(), CloudAgentRole::Agent);

    body["role"] = json!("coach");
    assert!(serde_json::from_value::<CloudAgentForm>(body).is_err());
}

#[test]
fn a_form_with_the_default_writes_no_new_key() {
    // so a replica that predates the field still reads the row of a person who never set it
    let form: CloudAgentForm = serde_json::from_value(stored()).unwrap();
    let written = serde_json::to_value(&form).unwrap();
    assert!(written.get("role").is_none(), "{written}");

    let mut set = form;
    set.role = Some(CloudAgentRole::Assistant);
    let written = serde_json::to_value(&set).unwrap();
    assert_eq!(written["role"], "assistant");
}

#[test]
fn the_removed_github_call_is_read_and_dropped_and_never_written() {
    // a row a 0.52.0 build wrote, and a client that still sends the setting
    for word in ["chat", "read_only", "anything"] {
        let mut body = stored();
        body["role"] = json!("assistant");
        body["githubCall"] = json!(word);
        let form: CloudAgentForm = serde_json::from_value(body).unwrap();
        assert_eq!(form.role(), CloudAgentRole::Assistant);
        let written = serde_json::to_value(form.normalized()).unwrap();
        assert!(written.get("githubCall").is_none(), "{written}");
    }
    // any other key is still not the form
    let mut body = stored();
    body["githubCalls"] = json!("chat");
    assert!(serde_json::from_value::<CloudAgentForm>(body).is_err());
}

#[test]
fn each_word_reads_back() {
    for role in CloudAgentRole::ALL {
        assert_eq!(CloudAgentRole::parse(role.as_str()), Some(role));
    }
    assert_eq!(CloudAgentRole::default(), CloudAgentRole::Agent);
}
