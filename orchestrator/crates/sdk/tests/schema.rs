//! The schemas and the operations of the chat API (ADR 0124).
//!
//! The set of procedures is written out here on purpose: adding or dropping an operation is a
//! decision, so it is a change to this list and not a side effect of editing a schema.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use orch_sdk::{CborCodec, ClientConfig, CratestackClient, Url, chat, public};

/// The 44 operations of `chat.cstack`, behind the identity layer.
const CHAT: [&str; 44] = [
    "getMe",
    "getMyUsage",
    "getConfig",
    "listAgents",
    "getRegistry",
    "listToolServers",
    "listUserToolServers",
    "createUserToolServer",
    "updateUserToolServer",
    "deleteUserToolServer",
    "authorizeUserToolServer",
    "listTeams",
    "createTeam",
    "getTeam",
    "replaceTeam",
    "deleteTeam",
    "listPrompts",
    "createPrompt",
    "getPrompt",
    "updatePrompt",
    "deletePrompt",
    "renderPrompt",
    "listThreads",
    "getThread",
    "patchThread",
    "deleteThread",
    "arrangeThread",
    "putThreadTools",
    "cancelThread",
    "closeChildSession",
    "startChildSession",
    "forkThread",
    "listBranches",
    "searchThreads",
    "shareThread",
    "unshareThread",
    "rotateThreadShare",
    "getSharedThread",
    "runAgent",
    "connectThread",
    "connectSharedThread",
    "getThreadHistory",
    "getSharedThreadHistory",
    "getAgentCapabilities",
];

/// The 4 operations of `public.cstack`, with no sign-in.
const PUBLIC: [&str; 4] = [
    "getPublicAuth",
    "getPublicSharedThread",
    "getPublicSharedThreadHistory",
    "connectPublicSharedThread",
];

/// The four AG-UI streams: the run and the three connects.
const STREAMS: [&str; 4] = [
    "runAgent",
    "connectThread",
    "connectSharedThread",
    "connectPublicSharedThread",
];

/// The operations of `docs/api/chat-api.yaml` that stay plain routes (ADR 0124): probes, the OAuth
/// callback and metadata, the export and the three artifact downloads.
const PLAIN_ROUTES: [&str; 8] = [
    "getHealth",
    "getReady",
    "finishUserToolAuthorization",
    "getOAuthClientMetadata",
    "exportThread",
    "getArtifact",
    "getSharedArtifact",
    "getPublicSharedArtifact",
];

/// One procedure as the `.cstack` text declares it.
#[derive(Debug)]
struct Declared {
    name: String,
    mutation: bool,
    stream: bool,
    allow: Option<String>,
}

/// The procedures of every file of a schema, read from the text.
fn declared(files: &[(&str, &str)]) -> Vec<Declared> {
    let mut found = Vec::new();
    for (_, text) in files {
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let line = line.trim();
            let (mutation, rest) = match line.strip_prefix("mutation procedure ") {
                Some(rest) => (true, rest),
                None => match line.strip_prefix("procedure ") {
                    Some(rest) => (false, rest),
                    None => continue,
                },
            };
            let name = rest.split('(').next().unwrap_or_default().trim().to_owned();
            // The attributes are the lines under the signature, up to the first blank line.
            let attributes: Vec<&str> = lines[at + 1..]
                .iter()
                .map(|l| l.trim())
                .take_while(|l| !l.is_empty())
                .collect();
            found.push(Declared {
                name,
                mutation,
                stream: attributes.contains(&"@stream"),
                allow: attributes
                    .iter()
                    .find_map(|l| l.strip_prefix("@allow(").and_then(|l| l.strip_suffix(')')))
                    .map(str::to_owned),
            });
        }
    }
    found
}

fn names(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn the_chat_schema_declares_exactly_the_chat_operations() {
    let text = declared(chat::SCHEMA_FILES);
    assert_eq!(text.len(), CHAT.len(), "a procedure is declared twice");
    let from_text: BTreeSet<String> = text.iter().map(|p| p.name.clone()).collect();
    assert_eq!(from_text, names(&CHAT));
    // the macro reads the same set the text declares
    let generated: BTreeSet<String> = chat::PROCEDURES.iter().map(|n| (*n).to_owned()).collect();
    assert_eq!(generated, names(&CHAT));
    assert_eq!(chat::PROCEDURE_COUNT, CHAT.len());
}

#[test]
fn the_public_schema_declares_exactly_the_public_operations() {
    let text = declared(public::SCHEMA_FILES);
    assert_eq!(text.len(), PUBLIC.len(), "a procedure is declared twice");
    let from_text: BTreeSet<String> = text.iter().map(|p| p.name.clone()).collect();
    assert_eq!(from_text, names(&PUBLIC));
    let generated: BTreeSet<String> = public::PROCEDURES.iter().map(|n| (*n).to_owned()).collect();
    assert_eq!(generated, names(&PUBLIC));
    assert_eq!(public::PROCEDURE_COUNT, PUBLIC.len());
}

#[test]
fn no_operation_is_in_both_schemas() {
    assert!(names(&CHAT).is_disjoint(&names(&PUBLIC)));
}

#[test]
fn every_operation_of_the_yaml_is_a_procedure_or_a_plain_route() {
    let yaml = include_str!("../../../../docs/api/chat-api.yaml");
    let in_yaml: BTreeSet<String> = yaml
        .lines()
        .filter_map(|line| line.trim().strip_prefix("operationId: "))
        .map(|id| id.trim().to_owned())
        .collect();
    let mut expected = names(&CHAT);
    expected.extend(names(&PUBLIC));
    expected.extend(names(&PLAIN_ROUTES));
    assert_eq!(in_yaml, expected);
}

#[test]
fn the_four_agui_operations_are_the_streams() {
    let mut all = declared(chat::SCHEMA_FILES);
    all.extend(declared(public::SCHEMA_FILES));
    let streams: BTreeSet<String> = all
        .iter()
        .filter(|p| p.stream)
        .map(|p| p.name.clone())
        .collect();
    assert_eq!(streams, names(&STREAMS));
}

#[test]
fn the_chat_operations_need_a_person_and_the_public_ones_nobody() {
    for procedure in declared(chat::SCHEMA_FILES) {
        assert_eq!(
            procedure.allow.as_deref(),
            Some("auth() != null"),
            "{}",
            procedure.name
        );
    }
    for procedure in declared(public::SCHEMA_FILES) {
        assert_eq!(
            procedure.allow.as_deref(),
            Some("true"),
            "{}",
            procedure.name
        );
    }
}

#[test]
fn a_write_is_a_mutation_and_a_read_is_not() {
    // POST, PUT, PATCH and DELETE are writes, except the two POSTs that only read: the search and
    // the render of a prompt.
    let reads = [
        "searchThreads",
        "renderPrompt",
        "getMe",
        "getMyUsage",
        "getConfig",
        "listAgents",
        "getRegistry",
        "listToolServers",
        "listUserToolServers",
        "listTeams",
        "getTeam",
        "listPrompts",
        "getPrompt",
        "listThreads",
        "getThread",
        "listBranches",
        "getSharedThread",
        "getThreadHistory",
        "getSharedThreadHistory",
        "getAgentCapabilities",
        "runAgent",
        "connectThread",
        "connectSharedThread",
    ];
    for procedure in declared(chat::SCHEMA_FILES) {
        assert_eq!(
            procedure.mutation,
            !reads.contains(&procedure.name.as_str()),
            "{}",
            procedure.name
        );
    }
    for procedure in declared(public::SCHEMA_FILES) {
        assert!(!procedure.mutation, "{}", procedure.name);
    }
}

fn runtime() -> CratestackClient {
    // Nothing is sent: building a client opens no connection.
    let base = Url::parse("http://localhost:1").expect("a URL");
    CratestackClient::new(ClientConfig::new(base), CborCodec)
}

#[test]
fn a_client_is_built_without_sending_anything() {
    let _chat = chat::client::Client::new(runtime());
    let _public = public::client::Client::new(runtime());
}

#[test]
fn a_client_with_compact_keys_is_built() {
    // The compact field keys are chosen when the client is built (ADR 0124); the generated key table
    // must be valid for both schemas.
    let _chat = chat::client::Client::with_compact_keys(runtime());
    let _public = public::client::Client::with_compact_keys(runtime());
}
