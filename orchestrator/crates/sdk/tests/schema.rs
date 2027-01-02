//! The schemas and the operations of the chat API (ADR 0125).
//!
//! The set of procedures is written out here on purpose: adding or dropping an operation is a
//! decision, so it is a change to this list and not a side effect of editing a schema.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeSet;

use orch_sdk::{CborCodec, ClientConfig, CratestackClient, Url, chat, public};

/// The operations of `chat.cstack`, behind the identity layer.
const CHAT: [&str; 198] = [
    "getMe",
    "getMyUsage",
    "getMyUsageBreakdown",
    "getConfig",
    "listAgents",
    "getRegistry",
    "listMyLinks",
    "startGithubLink",
    "completeGithubLink",
    "deleteGithubLink",
    "getCloudAgentGithub",
    "startCloudAgentGithub",
    "completeCloudAgentGithub",
    "deleteCloudAgentGithub",
    "listMyDevices",
    "registerDevice",
    "deleteDevice",
    "sendTestPush",
    "getNotificationSettings",
    "putNotificationSettings",
    "getNotification",
    "getThreadNotifications",
    "putThreadNotifications",
    "listMyApiKeys",
    "createApiKey",
    "revokeApiKey",
    "createInvitation",
    "listInvitations",
    "revokeInvitation",
    "redeemInvitation",
    "blockPerson",
    "unblockPerson",
    "listBlocks",
    "listSafetyStops",
    "listMyMemories",
    "createMyMemory",
    "editMyMemory",
    "deleteMyMemory",
    "getMyMemorySettings",
    "putMyMemorySettings",
    "listMyLessonPlaces",
    "listMyLessons",
    "forgetMyLesson",
    "forgetMyLessons",
    "getMyLearning",
    "putMyLearning",
    "putThreadMemory",
    "assignProfile",
    "unassignProfile",
    "listProfileAssignments",
    "deleteAccount",
    "rateAnswer",
    "listAnswerRatings",
    "reportAnswer",
    "answerApproval",
    "listPendingApprovals",
    "listMyCloudAgents",
    "getCloudAgentOffer",
    "createCloudAgent",
    "updateCloudAgent",
    "deleteCloudAgent",
    "wakeCloudAgent",
    "getCloudAgentAccess",
    "listSharedCloudAgents",
    "acceptCloudAgentInvitation",
    "listCloudAgentInvitations",
    "getCloudAgentSharing",
    "shareCloudAgent",
    "createCloudAgentInvitation",
    "revokeCloudAgentInvitation",
    "listProjects",
    "createProject",
    "enterAccountProjects",
    "shareProject",
    "getProject",
    "updateProject",
    "deleteProject",
    "getProjectAccess",
    "listProjectPeople",
    "setProjectRole",
    "removeProjectPerson",
    "listProjectInvitations",
    "createProjectInvitation",
    "revokeProjectInvitation",
    "previewProjectInvitation",
    "acceptProjectInvitation",
    "getProjectPledge",
    "putProjectPledge",
    "getProjectUsage",
    "offerProject",
    "withdrawProjectOffer",
    "answerProjectOffer",
    "listProjectThreads",
    "createProjectThread",
    "copyThreadToProject",
    "openProjectLine",
    "listProjectProposals",
    "closeProjectProposal",
    "listProjectAgents",
    "addProjectAgent",
    "removeProjectAgent",
    "listMyModelKeyProviders",
    "setMyModelKey",
    "deleteMyModelKey",
    "setMyModelKeyCap",
    "listKeyPledges",
    "putKeyPledge",
    "listMySkills",
    "getMySkill",
    "createMySkill",
    "updateMySkill",
    "deleteMySkill",
    "listSkillMarketplace",
    "getSkillMarketplaceItem",
    "listToolServers",
    "listUserToolServers",
    "createUserToolServer",
    "updateUserToolServer",
    "deleteUserToolServer",
    "listUserToolServerTools",
    "offerUserTools",
    "callUserTool",
    "prepareUserTools",
    "authorizeUserToolServer",
    "listSchedules",
    "createSchedule",
    "getSchedule",
    "deleteSchedule",
    "listTasks",
    "createTask",
    "getTask",
    "updateTask",
    "deleteTask",
    "runTask",
    "listTeams",
    "createTeam",
    "getTeam",
    "replaceTeam",
    "deleteTeam",
    "decideHandoff",
    "createComment",
    "listComments",
    "resolveComment",
    "deleteComment",
    "pinMessage",
    "listPins",
    "addTeamMember",
    "removeTeamMember",
    "decideCheckpoint",
    "listPrompts",
    "createPrompt",
    "getPrompt",
    "updatePrompt",
    "deletePrompt",
    "renderPrompt",
    "listThreads",
    "listThreadChanges",
    "checkRemovedThreads",
    "listHookThreads",
    "openMainThread",
    "getThread",
    "patchThread",
    "deleteThread",
    "arrangeThread",
    "putThreadTools",
    "cancelThread",
    "goOnInAccount",
    "closeChildSession",
    "startChildSession",
    "forkThread",
    "listBranches",
    "searchThreads",
    "getAccountSharing",
    "setAccountSharing",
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
    "exportThread",
    "listThreadArtifacts",
    "readArtifact",
    "readSharedArtifact",
    "importThread",
    "uploadAttachment",
    "uploadFile",
    "joinFile",
    "readFile",
    "deleteFile",
    "deleteThreadFiles",
    "listMyFiles",
    "deleteMyFile",
    "replaceMyFile",
];

/// The 5 operations of `public.cstack`, with no sign-in.
const PUBLIC: [&str; 5] = [
    "getPublicAuth",
    "getPublicSharedThread",
    "getPublicSharedThreadHistory",
    "connectPublicSharedThread",
    "readPublicSharedArtifact",
];

/// The files that leave as a stream of `FileFrame` (ADR 0129): the export and the kept files.
const FILE_STREAMS: [&str; 5] = [
    "exportThread",
    "readArtifact",
    "readSharedArtifact",
    "readFile",
    "readPublicSharedArtifact",
];

/// The four AG-UI streams: the run and the three connects.
const STREAMS: [&str; 4] = [
    "runAgent",
    "connectThread",
    "connectSharedThread",
    "connectPublicSharedThread",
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

/// The server forwards each procedure to a handler (ADR 0125): its tables say which, and name the same
/// procedures as the schemas, so a procedure cannot be added to a schema and left unserved, or served
/// with no schema.
#[test]
fn the_server_serves_exactly_the_procedures_of_the_schemas() {
    let routes = |table: &[orch_rpc::Route]| -> Vec<String> {
        table.iter().map(|route| route.name.to_owned()).collect()
    };
    let chat_routes = routes(orch_rpc::CHAT);
    assert_eq!(chat_routes.len(), CHAT.len(), "a procedure is served twice");
    assert_eq!(
        chat_routes.into_iter().collect::<BTreeSet<_>>(),
        names(&CHAT)
    );
    let public_routes = routes(orch_rpc::PUBLIC);
    assert_eq!(public_routes.len(), PUBLIC.len());
    assert_eq!(
        public_routes.into_iter().collect::<BTreeSet<_>>(),
        names(&PUBLIC)
    );
}

/// The four streams of the schemas are the four routes the server asks for as `application/cbor-seq`.
#[test]
fn the_streams_of_the_schemas_are_the_streams_of_the_server() {
    let served: BTreeSet<String> = orch_rpc::CHAT
        .iter()
        .chain(orch_rpc::PUBLIC)
        .filter(|route| route.stream)
        .map(|route| route.name.to_owned())
        .collect();
    assert_eq!(served, names(&STREAMS));
}

/// The five files of the schemas are the five routes the server answers as a stream of `FileFrame`.
#[test]
fn the_files_of_the_schemas_are_the_files_of_the_server() {
    let served: BTreeSet<String> = orch_rpc::CHAT
        .iter()
        .chain(orch_rpc::PUBLIC)
        .filter(|route| route.file)
        .map(|route| route.name.to_owned())
        .collect();
    assert_eq!(served, names(&FILE_STREAMS));
    let uploads: BTreeSet<String> = orch_rpc::CHAT
        .iter()
        .filter(|route| route.upload)
        .map(|route| route.name.to_owned())
        .collect();
    assert_eq!(
        uploads,
        names(&["importThread", "uploadAttachment", "uploadFile"])
    );
}

#[test]
fn the_four_agui_operations_and_the_five_files_are_the_streams() {
    let mut all = declared(chat::SCHEMA_FILES);
    all.extend(declared(public::SCHEMA_FILES));
    let streams: BTreeSet<String> = all
        .iter()
        .filter(|p| p.stream)
        .map(|p| p.name.clone())
        .collect();
    let mut want = names(&STREAMS);
    want.extend(names(&FILE_STREAMS));
    assert_eq!(streams, want);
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
        "getMyUsageBreakdown",
        "getConfig",
        "listAgents",
        "getRegistry",
        "listMyLinks",
        "listMyFiles",
        "getCloudAgentGithub",
        "listMyDevices",
        "getNotificationSettings",
        "getNotification",
        "getThreadNotifications",
        "listMyApiKeys",
        "listInvitations",
        "listBlocks",
        "listSafetyStops",
        "listMyMemories",
        "getMyMemorySettings",
        "listMyLessonPlaces",
        "listMyLessons",
        "getMyLearning",
        "listProfileAssignments",
        "listMyCloudAgents",
        "listUserToolServerTools",
        "offerUserTools",
        "getCloudAgentOffer",
        "getCloudAgentAccess",
        "getCloudAgentSharing",
        "getAccountSharing",
        "listSharedCloudAgents",
        "listCloudAgentInvitations",
        "listProjects",
        "getProject",
        "getProjectAccess",
        "listProjectPeople",
        "listProjectInvitations",
        "previewProjectInvitation",
        "getProjectPledge",
        "getProjectUsage",
        "listProjectThreads",
        "listProjectProposals",
        "listProjectAgents",
        "listMyModelKeyProviders",
        "listKeyPledges",
        "listMySkills",
        "getMySkill",
        "listSkillMarketplace",
        "getSkillMarketplaceItem",
        "listToolServers",
        "listUserToolServers",
        "listSchedules",
        "getSchedule",
        "listTasks",
        "getTask",
        "listTeams",
        "getTeam",
        "listPrompts",
        "getPrompt",
        "listThreads",
        "listThreadChanges",
        "checkRemovedThreads",
        "listHookThreads",
        "getThread",
        "listComments",
        "listPins",
        "listAnswerRatings",
        "listPendingApprovals",
        "listBranches",
        "getSharedThread",
        "getThreadHistory",
        "getSharedThreadHistory",
        "getAgentCapabilities",
        "runAgent",
        "connectThread",
        "connectSharedThread",
        "exportThread",
        "listThreadArtifacts",
        "readArtifact",
        "readSharedArtifact",
        "readFile",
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
    // The compact field keys are chosen when the client is built (ADR 0125); the generated key table
    // must be valid for both schemas.
    let _chat = chat::client::Client::with_compact_keys(runtime());
    let _public = public::client::Client::with_compact_keys(runtime());
}

/// A person's own model key is write only: the key is a field of the request that sets it, and of no other type, so
/// no answer of any procedure can hold it.
#[test]
fn the_model_key_is_a_field_of_its_request_and_of_no_answer() {
    let (_, text) = chat::SCHEMA_FILES
        .iter()
        .find(|(name, _)| name.ends_with("model_keys.cstack"))
        .expect("the model key schema is part of the chat schema");
    let mut current = String::new();
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("type ") {
            current = rest
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned();
        } else if line == "}" {
            current.clear();
        } else if !current.is_empty() && !line.starts_with("//") && !line.is_empty() {
            let field = line.split_whitespace().next().unwrap_or_default();
            fields.push((current.clone(), field.to_owned()));
        }
    }
    assert!(!fields.is_empty());
    let holders: Vec<&str> = fields
        .iter()
        .filter(|(_, field)| {
            let field = field.to_ascii_lowercase();
            ["key", "secret", "token", "apikey", "material"].contains(&field.as_str())
        })
        .map(|(ty, _)| ty.as_str())
        .collect();
    assert_eq!(holders, ["SetModelKeyRequest"], "{fields:?}");
}
