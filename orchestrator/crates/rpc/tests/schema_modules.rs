//! `chat.cstack` is served as six modules (ADR 0125, amended 2026-12-19), and these tests keep them equal to it.
//!
//! One CrateStack schema generates one dispatcher with one stack frame that grows with its procedures, so the
//! orchestrator serves `chat.cstack` as the six schemas of `schema/modules/`. A part is locked to its root, so the
//! module files cannot share the parts of `chat.cstack`; they are copies, written from `chat.cstack` and its parts by
//! `the_module_files_are_what_chat_gives` and never edited by hand:
//!
//! `ORCH_UPDATE_SCHEMA_MODULES=1 cargo test -p orch-rpc --test schema_modules`
//!
//! - every part of `chat.cstack` is in exactly one module;
//! - the types two modules share are in `schema/modules/common.cstack`;
//! - the module files are what the generator writes;
//! - the procedures of the modules are exactly those of `chat.cstack`, each with the same contract digest, so the
//!   contract lock and every installed app read the same contract;
//! - the route table of each module names exactly the procedures of its schema;
//! - no module has more than `MAX_PROCEDURES` procedures: a dispatcher's frame grows with each one.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use orch_rpc::Module;

/// A module's parts, by the name of the file in `schema/chat/` (no extension).
const PARTS: [(Module, &[&str]); 6] = [
    (
        Module::Conversation,
        &[
            "threads",
            "agui",
            "prompts",
            "approvals",
            "comments",
            "answer_ratings",
            "answer_reports",
        ],
    ),
    (
        Module::Collab,
        &["teams", "sharing", "files", "devices", "profiles"],
    ),
    (
        Module::Agents,
        &[
            "agents",
            "tools",
            "cloud_agents",
            "cloud_agent_github",
            "my_skills",
            "schedules",
        ],
    ),
    (
        Module::Identity,
        &[
            "me",
            "account",
            "signup",
            "blocks",
            "safety_stops",
            "apikeys",
            "links",
            "memory",
            "model_keys",
            "key_pledges",
        ],
    ),
    (Module::Projects, &["projects", "tasks", "own_tools"]),
    (Module::Files, &["my_files"]),
];

/// The most procedures one module may hold. A dispatcher's frame is about 6 KiB per procedure at `opt-level = 0`
/// (`tests/dispatcher_stack.rs` measures it). Split a module before it passes this; never raise it.
const MAX_PROCEDURES: usize = 40;

fn schema_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schema")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(schema_dir().join(path)).unwrap()
}

/// The `part` lines of `chat.cstack`, as the file names under `chat/`.
fn chat_parts() -> Vec<String> {
    read("chat.cstack")
        .lines()
        .filter_map(|line| line.strip_prefix("part \"chat/"))
        .map(|rest| {
            rest.trim_end_matches('"')
                .trim_end_matches(".cstack")
                .to_owned()
        })
        .collect()
}

/// The types that parts of more than one module use. A part is locked to its root, so such a type cannot stay in a
/// part: the generator takes it out of the copies and writes it to `schema/modules/common.cstack`, which every module
/// imports. `chat.cstack` and its parts keep it where it is, so nothing the web client or `orch-sdk` generate from
/// them changes. A module that uses a type another module's part declares fails to parse: add it here.
const COMMON: [&str; 13] = [
    "NoContent",
    "AccountLinkState",
    "AccountLinkView",
    "StartGithubLinkRequest",
    "StartedGithubLink",
    "CompleteGithubLinkRequest",
    "DeletedGithubLink",
    "AccessTier",
    "DeviceChannel",
    "EffectiveVisibility",
    "ReasoningEffort",
    "RosterMember",
    "TeamRoster",
];

/// Takes the declaration of `name` (with the comment lines just above it, and the blank line after it) out of `lines`.
fn take_declaration(lines: &mut Vec<String>, name: &str) -> Option<String> {
    let start = lines.iter().position(|line| {
        ["type ", "enum "]
            .iter()
            .any(|kind| line.strip_prefix(kind) == Some(&format!("{name} {{")))
    })?;
    let end = start + lines[start..].iter().position(|line| line == "}")?;
    let mut first = start;
    while first > 0 && lines[first - 1].starts_with("//") {
        first -= 1;
    }
    let block = lines[first..=end].join("\n");
    let after = if lines.get(end + 1).is_some_and(String::is_empty) {
        end + 2
    } else {
        end + 1
    };
    lines.drain(first..after);
    Some(block)
}

/// What the generator writes: the path under `schema/`, and the text.
fn derived() -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let chat = read("chat.cstack");
    let mut header: String = chat
        .lines()
        .take_while(|line| !line.starts_with("part "))
        .map(|line| {
            format!(
                "{}\n",
                line.replace("import \"shared/", "import \"../shared/")
            )
        })
        .collect();
    header.push_str("import \"common.cstack\"\n\n");
    let mut common: BTreeMap<&str, String> = BTreeMap::new();
    for (module, parts) in PARTS {
        let name = module.name();
        let mut root = format!(
            "// GENERATED from schema/chat.cstack and schema/chat/*.cstack by tests/schema_modules.rs. Do not edit: run\n\
             // `ORCH_UPDATE_SCHEMA_MODULES=1 cargo test -p orch-rpc --test schema_modules`.\n\
             //\n\
             // The `{name}` module of the chat API (ADR 0125): one schema, one dispatcher, so that no dispatcher's stack\n\
             // frame grows with the whole API. Below, the header of chat.cstack.\n\n{header}"
        );
        for part in parts {
            root.push_str(&format!("part \"{name}/{part}.cstack\"\n"));
            let text = read(&format!("chat/{part}.cstack"));
            let body = text
                .strip_prefix("part of \"../chat.cstack\"\n")
                .unwrap_or_else(|| {
                    panic!("chat/{part}.cstack does not start with `part of \"../chat.cstack\"`")
                });
            let mut lines: Vec<String> = body.lines().map(str::to_owned).collect();
            for shared in COMMON {
                if let Some(block) = take_declaration(&mut lines, shared) {
                    assert!(
                        common.insert(shared, block).is_none(),
                        "{shared} is declared twice"
                    );
                }
            }
            let body = lines.join("\n") + "\n";
            files.insert(
                format!("modules/{name}/{part}.cstack"),
                format!(
                    "part of \"../{name}.cstack\"\n\n// GENERATED from chat/{part}.cstack. Do not edit it here.\n{body}"
                ),
            );
        }
        files.insert(format!("modules/{name}.cstack"), root);
    }
    let missing: Vec<&str> = COMMON
        .into_iter()
        .filter(|name| !common.contains_key(name))
        .collect();
    assert!(missing.is_empty(), "no part declares {missing:?}");
    let blocks: Vec<&String> = COMMON.iter().map(|name| &common[name]).collect();
    files.insert(
        "modules/common.cstack".to_owned(),
        format!(
            "// GENERATED from schema/chat/*.cstack by tests/schema_modules.rs. Do not edit.\n\
             //\n\
             // The types that parts of more than one module use, which a part cannot hold: every module imports this file.\n\n{}\n",
            blocks.iter().map(|b| b.as_str()).collect::<Vec<_>>().join("\n\n")
        ),
    );
    files
}

#[test]
fn every_part_is_in_exactly_one_module() {
    let mut assigned: Vec<&str> = PARTS
        .iter()
        .flat_map(|(_, parts)| parts.iter().copied())
        .collect();
    assigned.sort_unstable();
    let mut chat = chat_parts();
    chat.sort_unstable();
    assert_eq!(
        assigned, chat,
        "the parts of chat.cstack and the parts the modules list differ: every part is in exactly one module"
    );
}

#[test]
fn the_module_files_are_what_chat_gives() {
    let update = std::env::var("ORCH_UPDATE_SCHEMA_MODULES").is_ok_and(|v| !v.is_empty());
    let derived = derived();
    if update {
        let modules = schema_dir().join("modules");
        let _ = std::fs::remove_dir_all(&modules);
        for (path, text) in &derived {
            let path = schema_dir().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        return;
    }
    let mut stale = Vec::new();
    for (path, text) in &derived {
        if std::fs::read_to_string(schema_dir().join(path))
            .ok()
            .as_deref()
            != Some(text)
        {
            stale.push(path.as_str());
        }
    }
    let on_disk: BTreeSet<String> = [
        "conversation",
        "collab",
        "agents",
        "identity",
        "projects",
        "files",
    ]
    .iter()
    .flat_map(|name| {
        let dir = schema_dir().join("modules").join(name);
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .map(move |entry| {
                format!(
                    "modules/{name}/{}",
                    entry.unwrap().file_name().to_string_lossy()
                )
            })
    })
    .collect();
    let extra: Vec<&String> = on_disk
        .iter()
        .filter(|path| !derived.contains_key(*path))
        .collect();
    assert!(
        stale.is_empty() && extra.is_empty(),
        "schema/modules is not what chat.cstack gives (stale or missing: {stale:?}; not generated: {extra:?}). \
         Run ORCH_UPDATE_SCHEMA_MODULES=1 cargo test -p orch-rpc --test schema_modules and commit the files."
    );
}

fn digests(path: &str) -> BTreeMap<String, String> {
    let schema = cratestack_parser::parse_schema_file(schema_dir().join(path)).unwrap();
    cratestack_core::op_contract_digests(&schema)
        .into_iter()
        .map(|(op, digest)| (op, cratestack_core::digest_hex(&digest)))
        .collect()
}

#[test]
fn the_modules_add_up_to_chat_exactly() {
    let chat = digests("chat.cstack");
    let mut joined: BTreeMap<String, String> = BTreeMap::new();
    for (module, _) in PARTS {
        let name = module.name();
        let ops = digests(&format!("modules/{name}.cstack"));
        assert!(
            ops.len() <= MAX_PROCEDURES,
            "the {name} module has {} procedures, over {MAX_PROCEDURES}: split it (tests/dispatcher_stack.rs)",
            ops.len()
        );
        for (op, digest) in ops {
            assert!(
                joined.insert(op.clone(), digest).is_none(),
                "{op} is in more than one module"
            );
        }
    }
    let missing: Vec<&String> = chat.keys().filter(|op| !joined.contains_key(*op)).collect();
    let extra: Vec<&String> = joined.keys().filter(|op| !chat.contains_key(*op)).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "the modules and chat.cstack differ: in chat.cstack only {missing:?}; in a module only {extra:?}"
    );
    // the same procedure, the same contract: an installed app's digest is read the same by a module
    assert_eq!(
        joined, chat,
        "a procedure's contract digest differs between its module and chat.cstack"
    );
}

#[test]
fn the_route_tables_name_the_procedures_of_their_schema() {
    let mut served: BTreeSet<String> = BTreeSet::new();
    for (module, _) in PARTS {
        let schema: BTreeSet<String> = digests(&format!("modules/{}.cstack", module.name()))
            .into_keys()
            .map(|op| op.trim_start_matches("procedure.").to_owned())
            .collect();
        let table: BTreeSet<String> = module
            .routes()
            .iter()
            .map(|route| route.name.to_owned())
            .collect();
        assert_eq!(
            table,
            schema,
            "the {} route table and schema differ",
            module.name()
        );
        served.extend(table);
    }
    let chat: BTreeSet<String> = digests("chat.cstack")
        .into_keys()
        .map(|op| op.trim_start_matches("procedure.").to_owned())
        .collect();
    assert_eq!(served, chat);
    let aggregate: BTreeSet<String> = orch_rpc::CHAT
        .iter()
        .map(|route| route.name.to_owned())
        .collect();
    assert_eq!(aggregate, chat, "CHAT is the six tables together");
    assert_eq!(
        orch_rpc::CHAT.len(),
        chat.len(),
        "a procedure is in one table only"
    );
}
