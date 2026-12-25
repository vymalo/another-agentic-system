//! Good files, and every kind of error: listed at once, naming the key and never a value.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{DispatcherOrder, ErrorKind, Role, SecretRef, Surface, render};
use support::{Fake, LONG, lines, load};

/// A file with only what is required.
const MINIMAL: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

fn minimal_env() -> Fake {
    Fake::default().env("DATABASE_URL", "postgres://u:pw@db/orch")
}

/// `docs/api/{name}.md` and every page of its folder `docs/api/{name}/`, in the order of their paths:
/// the contract as one text, as it was before the page was cut in short parts.
fn contract(name: &str) -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/api");
    let mut text = std::fs::read_to_string(dir.join(format!("{name}.md"))).unwrap();
    let mut files = Vec::new();
    let mut stack = vec![dir.join(name)];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                files.push(path);
            }
        }
    }
    files.sort();
    for file in files {
        text.push('\n');
        text.push_str(&std::fs::read_to_string(file).unwrap());
    }
    text
}

/// The example of `docs/api/examples/config/orchestrator.yaml`, so the document cannot drift from the types.
fn documented_example() -> String {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/api");
    std::fs::read_to_string(dir.join("examples/config/orchestrator.yaml")).unwrap()
}

/// The bodies of the `yaml` fences of a Markdown text, in order. A fence may be indented and its
/// info string is `yaml` alone or `yaml` and a space and a title (`yaml [orchestrator.yaml]`).
fn yaml_fences(markdown: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut open: Option<String> = None;
    for line in markdown.split_inclusive('\n') {
        let trimmed = line.trim_start();
        match open.as_mut() {
            Some(body) if trimmed.starts_with("```") => {
                blocks.push(std::mem::take(body));
                open = None;
            }
            Some(body) => body.push_str(line),
            None => {
                let is_yaml = trimmed
                    .strip_prefix("```yaml")
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\r', '\n']));
                if is_yaml {
                    open = Some(String::new());
                }
            }
        }
    }
    blocks
}

#[test]
fn a_minimal_file_is_valid_and_every_default_is_filled_in() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    let c = &valid.config;
    assert_eq!(c.server.listen, "0.0.0.0:8080");
    assert_eq!(c.server.role, Role::All);
    assert_eq!(c.server.shutdown_grace_secs, 15);
    assert_eq!(c.database.pool_values().max_connections, 10);
    assert_eq!(c.dispatcher.concurrency, 32);
    assert_eq!(c.dispatcher.outbox_lease_secs, 30);
    assert_eq!(c.dispatcher.order, DispatcherOrder::Fair);
    assert_eq!(c.inbox.lease_secs, 30);
    assert_eq!(c.inbox.poll_secs, 2);
    assert_eq!(c.inbox.parked_ttl_secs, 86_400);
    assert_eq!(c.inbox.max_attempts, 10);
    assert_eq!(c.gate.max_attempts_cap, 10);
    assert_eq!(c.gate.verifier_timeout_secs, 1800);
    assert_eq!(c.gate.verifier_watch_secs, 5);
    assert_eq!(c.gate.ci.timeout_secs, 3600);
    assert!(c.steps.record_tool_io);
    assert_eq!(
        (
            c.asks.max_depth,
            c.asks.max_per_job,
            c.asks.max_running,
            c.asks.timeout_secs
        ),
        (2, 16, 4, 1800),
        "the owner's decision 6 of plan 11"
    );
    assert_eq!(c.thread_tools.token_ttl_secs, 7200);
    assert_eq!(c.mcp.wait_max_secs, 3600);
    assert_eq!(c.mcp.wait_max_concurrent, 256);
    assert_eq!(c.mcp.wait_max_per_user, 16);
    assert!(c.tasks.title.is_none(), "no task, titles are off");
    assert!(c.tasks.description.is_none(), "no task, no descriptions");
    assert!(c.tasks.suggestions.is_none(), "no task, no suggestions");
    assert!(
        c.ui.show_descriptions,
        "the web shows descriptions by default"
    );
    assert_eq!(valid.prompts, orch_config::Prompts::default());
    assert_eq!(
        valid.secrets.database_url.expose(),
        "postgres://u:pw@db/orch"
    );
    assert_eq!(
        valid.secrets.database_url.reference(),
        &SecretRef::Env("DATABASE_URL".to_owned())
    );
    assert_eq!(
        valid.agents_file().unwrap(),
        std::path::Path::new("/etc/orchestrator/agents.yaml"),
        "a relative path is relative to the directory of the file"
    );
    // The surfaces and the attempts that depend on other keys are shown filled in.
    let shown = c.effective();
    assert_eq!(shown.server.surfaces, Some(vec![Surface::Agui]));
    assert_eq!(shown.gate.max_attempts, Some(3));
}

#[test]
fn a_cap_below_the_default_lowers_the_default_attempts() {
    let text = format!("{MINIMAL}gate:\n  maxAttemptsCap: 2\n");
    let valid = load(&text, &minimal_env()).unwrap();
    assert_eq!(valid.config.effective().gate.max_attempts, Some(2));
}

#[test]
fn the_limits_on_asks_have_ranges_and_say_which_key_is_out_of_them() {
    let ok = format!(
        "{MINIMAL}asks: {{ maxDepth: 4, maxPerJob: 64, maxRunning: 16, timeoutSecs: 7200 }}\n"
    );
    let c = load(&ok, &minimal_env()).unwrap().config;
    assert_eq!(
        (
            c.asks.max_depth,
            c.asks.max_per_job,
            c.asks.max_running,
            c.asks.timeout_secs
        ),
        (4, 64, 16, 7200)
    );
    let low =
        format!("{MINIMAL}asks: {{ maxDepth: 1, maxPerJob: 1, maxRunning: 1, timeoutSecs: 10 }}\n");
    assert!(load(&low, &minimal_env()).is_ok());
    for (key, value) in [
        ("maxDepth", "0"),
        ("maxDepth", "5"),
        ("maxPerJob", "0"),
        ("maxPerJob", "65"),
        ("maxRunning", "0"),
        ("maxRunning", "17"),
        ("timeoutSecs", "9"),
        ("timeoutSecs", "7201"),
    ] {
        let text = format!("{MINIMAL}asks: {{ {key}: {value} }}\n");
        let errors = lines(load(&text, &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with(&format!("asks.{key}: "))),
            "{key}: {value}: {errors:?}"
        );
    }
    // a key that is not one is refused, as everywhere
    let errors = lines(load(
        &format!("{MINIMAL}asks: {{ depth: 2 }}\n"),
        &minimal_env(),
    ));
    assert!(errors.iter().any(|l| l.starts_with("asks")), "{errors:?}");
}

#[test]
fn the_example_of_the_contract_is_valid() {
    let fake = Fake::default()
        .env("DATABASE_URL", "postgres://u:pw@db/orch")
        .env("WEBHOOK_GENERIC_SECRET", LONG)
        .env("WEBHOOK_GITHUB_SECRET", LONG)
        .env("WEBSEARCH_TOKEN", "search-token")
        .file("/run/secrets/registry-agent-token", "agent-token\n")
        .file(
            "/run/secrets/user-secrets-key",
            "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\n",
        )
        .file("/run/secrets/thread-tools", &format!("{LONG}\n"))
        .file(
            "/run/secrets/person-subject",
            "test-only-subject-key-0123456789abcdef\n",
        )
        .file(
            "/run/secrets/person-signing-k1",
            "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f\n-----END PRIVATE KEY-----\n",
        )
        .file(
            "/run/secrets/sharing",
            &format!("{}\n", LONG.to_uppercase()),
        );
    let valid = load(&documented_example(), &fake).unwrap_or_else(|e| panic!("{}", render(&e)));
    let c = &valid.config;
    assert_eq!(
        c.server.surfaces.as_ref().unwrap().len(),
        5,
        "all five surfaces"
    );
    assert_eq!(
        c.server.public_url.as_deref(),
        Some("https://chat.example.com")
    );
    assert_eq!(c.gate.ci.required, ["build"]);
    assert_eq!(c.sharing.mode, orch_config::SharingMode::Internal);
    let title = c.tasks.title.as_ref().unwrap();
    assert_eq!(
        (title.endpoint.as_str(), title.model.as_str()),
        ("small", "small-model")
    );
    let description = c.tasks.description.as_ref().unwrap();
    assert_eq!(description.endpoint, "default");
    assert_eq!(description.recompute.min_new_messages, 4);
    assert_eq!(
        valid.prompts.description.as_deref(),
        Some("Say in one or two sentences what the person wants and where it stands.")
    );
    assert!(c.ui.show_descriptions);
    assert_eq!(
        c.models.endpoints.keys().collect::<Vec<_>>(),
        ["default", "small"]
    );
    // A `{ file }` loses one trailing newline.
    assert_eq!(
        valid
            .secrets
            .registry_agent_token
            .as_ref()
            .unwrap()
            .expose(),
        "agent-token"
    );
    assert_eq!(valid.secrets.webhook_generic.len(), 1);
    assert_eq!(valid.secrets.webhook_github.len(), 1);
    // where a person's own credentials are sealed (ADR 0046)
    assert_eq!(valid.secrets.user_secret_keys.len(), 1);
    assert_eq!(valid.secrets.user_secret_keys[0].id, "k1");
    assert_eq!(
        c.secrets.as_ref().unwrap().pg.as_ref().unwrap().current,
        "k1"
    );
    // the servers a person may attach (ADR 0024)
    let servers = &c.tool_servers;
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].id, "websearch");
    assert_eq!(servers[0].agents.as_deref().map(<[String]>::len), Some(2));
    assert_eq!(
        valid.secrets.tool_servers["websearch"]
            .bearer
            .as_ref()
            .unwrap()
            .expose(),
        "search-token"
    );
}

#[test]
fn anchors_and_merge_keys_are_resolved_before_validation() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
inbox: &timing
  leaseSecs: 9
  pollSecs: 4
dispatcher:
  <<: { concurrency: 5 }
  outboxLeaseSecs: 7
";
    let valid = load(text, &minimal_env()).unwrap();
    assert_eq!(valid.config.inbox.lease_secs, 9);
    assert_eq!(valid.config.dispatcher.concurrency, 5);
    assert_eq!(valid.config.dispatcher.outbox_lease_secs, 7);
}

/// `dispatcher.order` (ADR 0066): `fair` or `fifo`, `fair` without the key, and nothing else.
#[test]
fn the_dispatcher_order_is_fair_or_fifo() {
    let with = |order: &str| {
        format!(
            "\
version: 1
database: {{ url: {{ env: DATABASE_URL }} }}
agents: {{ file: agents.yaml }}
dispatcher: {{ order: {order} }}
"
        )
    };
    for (word, want) in [
        ("fair", DispatcherOrder::Fair),
        ("fifo", DispatcherOrder::Fifo),
    ] {
        let valid = load(&with(word), &minimal_env()).unwrap();
        assert_eq!(valid.config.dispatcher.order, want, "{word}");
        assert_eq!(want.as_str(), word);
    }
    assert_eq!(
        lines(load(&with("lifo"), &minimal_env())),
        ["dispatcher.order: not an allowed value (allowed: fair, fifo)"]
    );
    let listed = lines(load(&with("[fair]"), &minimal_env()));
    assert!(
        !listed.is_empty() && listed.iter().all(|e| e.starts_with("dispatcher.order:")),
        "{listed:?}"
    );
}

#[test]
fn a_syntax_error_is_reported_alone_with_its_place() {
    let errors = lines(load("version: 1\ndatabase: [\n", &minimal_env()));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("the YAML cannot be read (line "),
        "{errors:?}"
    );
}

#[test]
fn a_repeated_key_is_an_error_never_the_last_one_winning() {
    let text = format!("{MINIMAL}server:\n  listen: 0.0.0.0:1\n  listen: 0.0.0.0:2\n");
    let errors = load(&text, &minimal_env()).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0].kind, ErrorKind::DuplicateKey { .. }));
    assert_eq!(errors[0].path, "server");
    assert!(errors[0].to_string().contains("`listen`"), "{}", errors[0]);
    assert!(
        !errors[0].to_string().contains("0.0.0.0:"),
        "a value is not repeated back"
    );
}

#[test]
fn a_tag_and_a_key_that_is_not_a_string_are_errors_at_their_path() {
    let text = "\
version: 1
database: { url: !secret DATABASE_URL }
agents: { file: agents.yaml, 5: x }
";
    let errors = load(text, &minimal_env()).unwrap_err();
    let kinds: Vec<_> = errors.iter().map(|e| (e.path.as_str(), &e.kind)).collect();
    assert!(
        kinds.contains(&("database.url", &ErrorKind::Tag)),
        "{kinds:?}"
    );
    assert!(
        kinds.contains(&("agents", &ErrorKind::NonStringKey)),
        "{kinds:?}"
    );
}

#[test]
fn the_document_must_be_a_mapping_with_a_version() {
    assert_eq!(
        lines(load("- a\n- b\n", &minimal_env())),
        ["the configuration must be a mapping, starting with `version: 1`"]
    );
    for text in [
        "database: { url: { env: DATABASE_URL } }\n",
        "version: 2\ndatabase: { url: { env: DATABASE_URL } }\n",
        "version: one\ndatabase: { url: { env: DATABASE_URL } }\n",
    ] {
        let errors = lines(load(text, &minimal_env()));
        assert_eq!(
            errors,
            ["version: this build reads version 1 (write `version: 1`)"],
            "{text}"
        );
    }
}

/// Every shape error of a file is listed, each with its key path, in one run.
#[test]
fn every_shape_error_is_listed_at_once() {
    let text = "\
version: 1
server:
  listen: 0.0.0.0:8080
  role: boss
  surfaces: [agui, chat-api]
  nonsense: true
log: { format: yaml }
database:
  maxConnections: 1
dispatcher: { concurrency: many, outboxLeaseSecs: 2 }
agents:
  registry: { timeoutSecs: 61 }
gate: { require: [ci, magic], maxAttemptsCap: 101 }
webhooks:
  generic: { secrets: [] }
  github: { secrets: [{ env: A }, { env: B }, { env: C }] }
threadTools: { secret: plain-text }
auth: { devUser: 5 }
";
    let errors = lines(load(text, &minimal_env()));
    let want = [
        "agents.registry.timeoutSecs: must be at most 60",
        "agents.registry.url: required key is missing",
        "auth.devUser: expected string",
        "database.maxConnections: must be at least 2",
        "database.url: required key is missing",
        "dispatcher.concurrency: expected integer",
        "dispatcher.outboxLeaseSecs: must be at least 3",
        "gate.maxAttemptsCap: must be at most 100",
        "gate.require[1]: not an allowed value (allowed: ci, agent-checks, verifier)",
        "log.format: not an allowed value (allowed: json, text)",
        "server.nonsense: unknown key",
        "server.role: not an allowed value (allowed: all, control-plane, worker)",
        "server.surfaces[1]: not an allowed value (allowed: agui, mcp, thread-tools, webhook-generic, webhook-github, webhook-github-apps)",
        "threadTools.secret: a secret is a reference: `{ env: NAME }` or `{ file: PATH }`",
        "webhooks.generic.secrets: needs at least 1 item(s)",
        "webhooks.github.secrets: takes at most 2 item(s)",
    ];
    assert_eq!(errors, want);
}

#[test]
fn a_plain_string_is_refused_wherever_a_secret_goes() {
    // One file with a string at each of the nine secrets.
    let text = "\
version: 1
database: { url: postgres://u:hunter2@db/orch }
agents:
  file: agents.yaml
  registry: { url: https://r.example.com/agents, token: plain, agentToken: plain }
threadTools: { url: http://orch:8080, secret: plain, previousSecret: plain }
webhooks:
  generic: { secrets: [plain] }
  github: { secrets: [plain] }
artifacts:
  store: s3
  s3: { bucket: files, accessKeyId: plain, secretAccessKey: plain }
";
    let errors = lines(load(text, &minimal_env()));
    let reference = "a secret is a reference: `{ env: NAME }` or `{ file: PATH }`";
    let want = [
        "agents.registry.agentToken",
        "agents.registry.token",
        "artifacts.s3.accessKeyId",
        "artifacts.s3.secretAccessKey",
        "database.url",
        "threadTools.previousSecret",
        "threadTools.secret",
        "webhooks.generic.secrets[0]",
        "webhooks.github.secrets[0]",
    ]
    .map(|key| format!("{key}: {reference}"));
    assert_eq!(errors, want);
    assert!(
        !render(&load(text, &minimal_env()).unwrap_err()).contains("hunter2"),
        "the value of a secret is never in the message"
    );
}

#[test]
fn a_reference_with_the_wrong_members_is_refused_as_not_a_reference() {
    for secret in [
        "{ vault: x }",
        "{ env: x, file: y }",
        "{ env: 5 }",
        "[ x ]",
        "5",
    ] {
        let text = format!("version: 1\ndatabase: {{ url: {secret} }}\nagents: {{ file: a }}\n");
        assert_eq!(
            lines(load(&text, &minimal_env())),
            ["database.url: a secret is a reference: `{ env: NAME }` or `{ file: PATH }`"],
            "{secret}"
        );
    }
}

#[test]
fn unknown_keys_are_errors_and_reserved_keys_name_what_brings_them() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml, nonsense: 1 }
tasks:
  turnSummary: {}
  stepLabel: {}
";
    let errors = lines(load(text, &minimal_env()));
    let find = |key: &str| {
        errors
            .iter()
            .find(|l| l.starts_with(&format!("{key}: ")))
            .unwrap()
    };
    assert_eq!(find("agents.nonsense"), "agents.nonsense: unknown key");
    for (key, by) in [
        ("tasks.turnSummary", "no PR yet"),
        ("tasks.stepLabel", "no PR yet"),
    ] {
        let line = find(key);
        assert!(
            line.contains("reserved for") && line.contains(by) && line.contains("not built yet"),
            "{line}"
        );
    }
    // `artifacts` is built (ADR 0032, S10 and S11): none of its keys is reserved
    assert!(
        !errors.iter().any(|l| l.starts_with("artifacts: ")
            || l.starts_with("artifacts.store")
            || l.starts_with("artifacts.fs")),
        "{errors:?}"
    );
    // S18 built these: they are keys now, not reservations
    let built = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
models: { endpoints: { default: { baseUrl: 'https://m.example.com/v1' } } }
tasks:
  title: { endpoint: default, model: m, system: { inline: x }, maxTokens: 9, language: conversation }
  description: { endpoint: default, model: m }
ui: { showDescriptions: false }
";
    load(built, &minimal_env()).unwrap();
}

const S3_ENV: [(&str, &str); 2] = [
    ("S3_ACCESS_KEY_ID", "AKIDEXAMPLE"),
    ("S3_SECRET_ACCESS_KEY", "s3cr3t-access-key"),
];

fn s3_env() -> Fake {
    S3_ENV
        .iter()
        .fold(minimal_env(), |fake, (name, value)| fake.env(name, value))
}

/// The artifact store (ADR 0032).
mod artifacts {
    use orch_config::{
        ArtifactStoreKind, DEFAULT_MAX_FILE_BYTES, DEFAULT_MAX_PER_JOB_BYTES, DEFAULT_S3_REGION,
    };

    use super::*;

    const S3: &str = "\
artifacts:
  store: s3
  s3:
    bucket: orchestrator-files
    endpoint: https://minio.example.com:9000
    prefix: prod/files
    accessKeyId: { env: S3_ACCESS_KEY_ID }
    secretAccessKey: { env: S3_SECRET_ACCESS_KEY }
";

    #[test]
    fn no_section_is_no_store() {
        let valid = load(MINIMAL, &minimal_env()).unwrap();
        assert!(valid.config.artifacts.is_none());
        assert!(valid.artifacts_fs_root().is_none());
        assert!(valid.secrets.s3_access_key_id.is_none());
        let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
        assert!(!shown.contains("artifacts"), "{shown}");
    }

    #[test]
    fn a_directory_store_is_valid_with_its_defaults() {
        let text = format!("{MINIMAL}artifacts:\n  store: fs\n  fs: {{ root: files }}\n");
        let valid = load(&text, &minimal_env()).unwrap();
        let artifacts = valid.config.artifacts.as_ref().unwrap();
        assert_eq!(artifacts.store, ArtifactStoreKind::Fs);
        assert_eq!(artifacts.max_file_bytes, DEFAULT_MAX_FILE_BYTES);
        assert_eq!(DEFAULT_MAX_FILE_BYTES, 10 * 1024 * 1024);
        assert_eq!(
            valid.artifacts_fs_root().unwrap(),
            std::path::Path::new("/etc/orchestrator/files"),
            "relative to the directory of the file"
        );
        let absolute = format!(
            "{MINIMAL}artifacts: {{ store: fs, fs: {{ root: /var/lib/orchestrator/artifacts }}, maxFileBytes: 1 }}\n"
        );
        let valid = load(&absolute, &minimal_env()).unwrap();
        assert_eq!(
            valid.artifacts_fs_root().unwrap(),
            std::path::Path::new("/var/lib/orchestrator/artifacts")
        );
        assert_eq!(valid.config.artifacts.unwrap().max_file_bytes, 1);
        assert!(valid.secrets.s3_access_key_id.is_none());
    }

    #[test]
    fn the_job_limit_and_the_fetch_hosts_default_to_100_mib_and_none() {
        let text = format!("{MINIMAL}artifacts:\n  store: fs\n  fs: {{ root: files }}\n");
        let artifacts = load(&text, &minimal_env())
            .unwrap()
            .config
            .artifacts
            .unwrap();
        assert_eq!(artifacts.max_per_job_bytes, DEFAULT_MAX_PER_JOB_BYTES);
        assert_eq!(DEFAULT_MAX_PER_JOB_BYTES, 100 * 1024 * 1024);
        assert!(artifacts.fetch_hosts.is_empty());
        let set = format!(
            "{MINIMAL}artifacts: {{ store: fs, fs: {{ root: files }}, maxPerJobBytes: 5, \
             fetchHosts: [files.example.com, \"10.0.0.5:8080\"] }}\n"
        );
        let artifacts = load(&set, &minimal_env())
            .unwrap()
            .config
            .artifacts
            .unwrap();
        assert_eq!(artifacts.max_per_job_bytes, 5);
        assert_eq!(
            artifacts.fetch_hosts,
            ["files.example.com", "10.0.0.5:8080"]
        );
    }

    #[test]
    fn fetch_hosts_are_hosts_and_the_job_limit_has_a_range() {
        let bad = format!(
            "{MINIMAL}artifacts: {{ store: fs, fs: {{ root: files }}, \
             fetchHosts: [\"https://files.example.com\", \"*.example.com\", ok.example.com] }}\n"
        );
        let errors = lines(load(&bad, &minimal_env()));
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(
            errors[0].starts_with("artifacts.fetchHosts[0]: not a host name"),
            "{errors:?}"
        );
        assert!(
            errors[1].starts_with("artifacts.fetchHosts[1]: not a host name"),
            "{errors:?}"
        );
        for value in ["0", "4294967297"] {
            let text = format!(
                "{MINIMAL}artifacts: {{ store: fs, fs: {{ root: files }}, maxPerJobBytes: {value} }}\n"
            );
            let errors = lines(load(&text, &minimal_env()));
            assert!(
                errors
                    .iter()
                    .any(|l| l.starts_with("artifacts.maxPerJobBytes: ")),
                "{value}: {errors:?}"
            );
        }
    }

    #[test]
    fn an_s3_store_is_valid_and_its_credentials_are_read_by_reference() {
        let valid = load(&format!("{MINIMAL}{S3}"), &s3_env()).unwrap();
        let artifacts = valid.config.artifacts.as_ref().unwrap();
        assert_eq!(artifacts.store, ArtifactStoreKind::S3);
        let s3 = artifacts.s3.as_ref().unwrap();
        assert_eq!(s3.bucket, "orchestrator-files");
        assert_eq!(s3.region, DEFAULT_S3_REGION);
        assert_eq!(s3.timeout_secs, 60);
        assert_eq!(s3.prefix.as_deref(), Some("prod/files"));
        assert_eq!(
            valid.secrets.s3_access_key_id.as_ref().unwrap().expose(),
            "AKIDEXAMPLE"
        );
        assert_eq!(
            valid
                .secrets
                .s3_secret_access_key
                .as_ref()
                .unwrap()
                .reference(),
            &SecretRef::Env("S3_SECRET_ACCESS_KEY".to_owned())
        );
        assert!(valid.artifacts_fs_root().is_none());
        // `--print-config` shows references and never a value
        let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
        assert!(shown.contains("S3_SECRET_ACCESS_KEY"), "{shown}");
        assert!(
            !shown.contains("AKIDEXAMPLE") && !shown.contains("s3cr3t"),
            "{shown}"
        );
        let debug = format!("{valid:?}");
        assert!(
            !debug.contains("AKIDEXAMPLE") && !debug.contains("s3cr3t"),
            "{debug}"
        );
    }

    #[test]
    fn credentials_can_be_read_from_files_and_cannot_be_unset() {
        let text = format!("{MINIMAL}{S3}")
            .replace("{ env: S3_SECRET_ACCESS_KEY }", "{ file: /run/secrets/s3 }");
        let fake = Fake::default()
            .env("DATABASE_URL", "postgres://u:pw@db/orch")
            .env("S3_ACCESS_KEY_ID", "AKIDEXAMPLE")
            .file("/run/secrets/s3", "from-a-file\n");
        let valid = load(&text, &fake).unwrap();
        assert_eq!(
            valid.secrets.s3_secret_access_key.unwrap().expose(),
            "from-a-file"
        );
        // a variable that is not set is exit 78, naming the key and the variable
        let errors = lines(load(&format!("{MINIMAL}{S3}"), &minimal_env()));
        assert_eq!(
            errors,
            [
                "artifacts.s3.accessKeyId: the environment variable S3_ACCESS_KEY_ID is unset or empty",
                "artifacts.s3.secretAccessKey: the environment variable S3_SECRET_ACCESS_KEY is unset or empty",
            ]
        );
    }

    /// `orchestrator artifacts migrate` (ADR 0058 A5.4) needs the store and nothing else: it must
    /// not be asked for the database, the thread-tools key or a model key, which a Job that only
    /// reads a volume and writes a bucket has no reason to hold.
    mod the_store_alone {
        use orch_config::{ConfigError, ValidatedArtifacts};

        use super::*;

        /// A file that names secrets a migration is never given.
        const WHOLE: &str = "\
version: 1
database: { url: { file: /run/secrets/db/uri } }
agents: { file: agents.yaml }
threadTools:
  url: http://orch:8080
  secret: { file: /run/secrets/orchestrator/thread-tools-secret }
log: { format: text }
";

        fn only_the_store(text: &str, fake: &Fake) -> Result<ValidatedArtifacts, Vec<ConfigError>> {
            let tree = orch_config::parse_yaml(text).unwrap();
            orch_config::check(&tree)
                .unwrap()
                .validate_artifacts(std::path::Path::new("/etc/orchestrator"), fake)
        }

        fn store_env() -> Fake {
            Fake::default()
                .env("S3_ACCESS_KEY_ID", "AKIDEXAMPLE")
                .env("S3_SECRET_ACCESS_KEY", "s3cr3t-access-key")
        }

        #[test]
        fn the_database_and_the_other_secrets_are_not_asked_for() {
            let text = format!("{WHOLE}{S3}");
            // the whole file cannot be loaded here: the database and the thread-tools key are unset
            let errors = lines(load(&text, &store_env()));
            assert!(
                errors.iter().any(|l| l.starts_with("database.url: ")),
                "{errors:?}"
            );

            let valid = only_the_store(&text, &store_env()).unwrap();
            let s3 = valid.artifacts.s3.as_ref().unwrap();
            assert_eq!(s3.bucket, "orchestrator-files");
            assert_eq!(valid.artifacts.max_file_bytes, 10 * 1024 * 1024);
            assert_eq!(
                valid.s3_access_key_id.as_ref().unwrap().expose(),
                "AKIDEXAMPLE"
            );
            assert_eq!(
                valid.s3_secret_access_key.as_ref().unwrap().expose(),
                "s3cr3t-access-key"
            );
            assert_eq!(valid.log_format, orch_config::LogFormat::Text);
            let debug = format!("{valid:?}");
            assert!(
                !debug.contains("AKIDEXAMPLE") && !debug.contains("s3cr3t"),
                "{debug}"
            );
        }

        #[test]
        fn a_credential_that_does_not_resolve_is_named_and_nothing_else_is() {
            let text = format!("{WHOLE}{S3}");
            let errors: Vec<_> = only_the_store(&text, &Fake::default())
                .unwrap_err()
                .iter()
                .map(ToString::to_string)
                .collect();
            assert_eq!(
                errors,
                [
                    "artifacts.s3.accessKeyId: the environment variable S3_ACCESS_KEY_ID is unset or empty",
                    "artifacts.s3.secretAccessKey: the environment variable S3_SECRET_ACCESS_KEY is unset or empty",
                ]
            );
        }

        #[test]
        fn the_rules_of_the_store_apply_and_those_of_the_rest_do_not() {
            // no agents file: the whole file refuses that, the store does not care
            let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
artifacts:
  store: s3
  s3:
    bucket: My_Bucket
    accessKeyId: { env: S3_ACCESS_KEY_ID }
    secretAccessKey: { env: S3_SECRET_ACCESS_KEY }
";
            let errors: Vec<_> = only_the_store(text, &store_env())
                .unwrap_err()
                .iter()
                .map(ToString::to_string)
                .collect();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].starts_with("artifacts.s3.bucket: "), "{errors:?}");
        }

        #[test]
        fn a_file_without_a_store_is_refused_naming_the_key() {
            let errors: Vec<_> = only_the_store(WHOLE, &store_env())
                .unwrap_err()
                .iter()
                .map(ToString::to_string)
                .collect();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].starts_with("artifacts: "), "{errors:?}");
        }

        /// A bucket address, the checks of the section that the server makes: the Job refuses what the
        /// server refuses, instead of copying into a bucket whose configuration the server would
        /// not start with.
        fn s3_with(extra: &str) -> String {
            format!(
                "{WHOLE}artifacts:\n  store: s3\n  s3:\n    bucket: files\n    \
                 accessKeyId: {{ env: S3_ACCESS_KEY_ID }}\n    secretAccessKey: {{ env: S3_SECRET_ACCESS_KEY }}\n{extra}"
            )
        }

        fn errors_of(text: &str) -> Vec<String> {
            only_the_store(text, &store_env())
                .unwrap_err()
                .iter()
                .map(ToString::to_string)
                .collect()
        }

        #[test]
        fn what_the_server_refuses_of_the_section_the_store_alone_refuses_too() {
            // a redirect with no host to redirect to
            let errors = errors_of(&s3_with("    downloads: redirect\n"));
            assert_eq!(
                errors,
                [
                    "artifacts.s3.downloads: redirect needs artifacts.s3.publicEndpoint: the host the browser is sent to"
                ],
                "{errors:?}"
            );
            // an http public endpoint in production
            let production = "server: { environment: production }\n";
            let text = format!(
                "{production}{}",
                s3_with("    publicEndpoint: http://files.example.com\n")
            );
            let errors = errors_of(&text);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(
                errors[0].starts_with("artifacts.s3.publicEndpoint: "),
                "{errors:?}"
            );
            // and the same address is fine outside production
            only_the_store(
                &s3_with("    publicEndpoint: http://files.example.com\n"),
                &store_env(),
            )
            .unwrap();
            // an address that is not one
            let errors = errors_of(&s3_with("    publicEndpoint: not a url\n"));
            assert!(
                errors[0].starts_with("artifacts.s3.publicEndpoint: "),
                "{errors:?}"
            );
        }

        #[test]
        fn the_upload_rules_of_the_section_apply_and_those_of_the_thread_tools_do_not() {
            // an upload larger than a job may keep
            let upload = "  maxPerJobBytes: 1000\n  upload: { maxBytes: 5000 }\n";
            let errors = errors_of(&s3_with(upload));
            assert!(
                errors
                    .iter()
                    .any(|e| e.starts_with("artifacts.upload.maxBytes: ")),
                "{errors:?}"
            );
            // an upload needs a public endpoint to presign for
            let errors = errors_of(&s3_with("  upload: { maxBytes: 5000 }\n"));
            assert!(
                errors
                    .iter()
                    .any(|e| e.starts_with("artifacts.upload: ") && e.contains("publicEndpoint")),
                "{errors:?}"
            );
            // with the section right, the thread-tools surface the server needs for `request_upload` is
            // not the store's business: this process mounts no surface
            let good = format!(
                "{}  upload: {{ maxBytes: 5000 }}\n",
                s3_with("    publicEndpoint: https://files.example.com\n")
            );
            let without_tools = good.replace(
                "threadTools:\n  url: http://orch:8080\n  secret: { file: /run/secrets/orchestrator/thread-tools-secret }\n",
                "",
            );
            only_the_store(&without_tools, &store_env()).unwrap();
        }

        #[test]
        fn a_directory_store_needs_no_credential_and_has_none() {
            let text = format!("{WHOLE}artifacts: {{ store: fs, fs: {{ root: files }} }}\n");
            let valid = only_the_store(&text, &Fake::default()).unwrap();
            assert!(valid.s3_access_key_id.is_none() && valid.s3_secret_access_key.is_none());
            assert_eq!(valid.artifacts.store, ArtifactStoreKind::Fs);
        }
    }

    #[test]
    fn s3_without_a_bucket_or_a_section_is_refused() {
        let no_bucket = "\
artifacts:
  store: s3
  s3: { accessKeyId: { env: S3_ACCESS_KEY_ID }, secretAccessKey: { env: S3_SECRET_ACCESS_KEY } }
";
        assert_eq!(
            lines(load(&format!("{MINIMAL}{no_bucket}"), &s3_env())),
            ["artifacts.s3.bucket: required key is missing"]
        );
        let no_section = "artifacts: { store: s3 }\n";
        assert_eq!(
            lines(load(&format!("{MINIMAL}{no_section}"), &s3_env())),
            ["artifacts.s3: required when artifacts.store is s3"]
        );
        let no_credentials = "artifacts: { store: s3, s3: { bucket: files } }\n";
        assert_eq!(
            lines(load(&format!("{MINIMAL}{no_credentials}"), &s3_env())),
            [
                "artifacts.s3.accessKeyId: required key is missing",
                "artifacts.s3.secretAccessKey: required key is missing",
            ]
        );
    }

    #[test]
    fn a_store_needs_its_section_and_refuses_the_other_ones() {
        let cases = [
            (
                "artifacts: { store: fs }",
                vec!["artifacts.fs: required when artifacts.store is fs"],
            ),
            (
                "artifacts: { store: fs, fs: { root: x }, s3: { bucket: files, accessKeyId: { env: S3_ACCESS_KEY_ID }, secretAccessKey: { env: S3_SECRET_ACCESS_KEY } } }",
                vec!["artifacts.s3: only with artifacts.store: s3; this file's store is fs"],
            ),
            (
                "artifacts: { store: s3, fs: { root: x }, s3: { bucket: files, accessKeyId: { env: S3_ACCESS_KEY_ID }, secretAccessKey: { env: S3_SECRET_ACCESS_KEY } } }",
                vec!["artifacts.fs: only with artifacts.store: fs; this file's store is s3"],
            ),
            (
                "artifacts: { fs: { root: x } }",
                vec!["artifacts.store: required key is missing"],
            ),
            (
                "artifacts: { store: gcs }",
                vec!["artifacts.store: not an allowed value (allowed: fs, s3)"],
            ),
            (
                "artifacts: { store: fs, fs: {} }",
                vec!["artifacts.fs.root: required key is missing"],
            ),
            (
                "artifacts: { store: fs, fs: { root: '  ' } }",
                vec!["artifacts.fs.root: must name a directory"],
            ),
        ];
        for (section, want) in cases {
            assert_eq!(
                lines(load(&format!("{MINIMAL}{section}\n"), &s3_env())),
                want,
                "{section}"
            );
        }
    }

    #[test]
    fn the_values_of_the_section_are_checked_and_every_error_is_listed() {
        let text = "\
artifacts:
  store: s3
  maxFileBytes: 0
  s3:
    bucket: Not_A_Bucket
    region: US East
    endpoint: ftp://files.example.com
    prefix: ../escape
    accessKeyId: { env: S3_ACCESS_KEY_ID }
    secretAccessKey: { env: S3_SECRET_ACCESS_KEY }
    timeoutSecs: 0
";
        let errors = lines(load(&format!("{MINIMAL}{text}"), &s3_env()));
        assert_eq!(
            errors.len(),
            2,
            "the shape errors come first and alone: {errors:?}"
        );
        assert!(
            errors[0].starts_with("artifacts.maxFileBytes: "),
            "{errors:?}"
        );
        assert!(
            errors[1].starts_with("artifacts.s3.timeoutSecs: "),
            "{errors:?}"
        );
        let text = text
            .replace("maxFileBytes: 0", "maxFileBytes: 268435457")
            .replace("timeoutSecs: 0", "timeoutSecs: 5");
        let errors = lines(load(&format!("{MINIMAL}{text}"), &s3_env()));
        assert!(
            errors[0].starts_with("artifacts.maxFileBytes: "),
            "{errors:?}"
        );
        let text = text.replace("maxFileBytes: 268435457", "maxFileBytes: 268435456");
        let errors = lines(load(&format!("{MINIMAL}{text}"), &s3_env()));
        let keys: Vec<_> = errors
            .iter()
            .map(|l| l.split(':').next().unwrap())
            .collect();
        assert_eq!(
            keys,
            [
                "artifacts.s3.bucket",
                "artifacts.s3.endpoint",
                "artifacts.s3.prefix",
                "artifacts.s3.region",
            ],
            "{errors:?}"
        );
        for bucket in [
            "ab",
            "-bucket",
            "bucket-",
            "Bucket",
            "a_b_c",
            &"a".repeat(64),
            "a/b/c",
        ] {
            let text = format!("{MINIMAL}{S3}").replace("orchestrator-files", bucket);
            assert!(load(&text, &s3_env()).is_err(), "{bucket}");
        }
        for bucket in ["abc", "my.bucket-1", &"a".repeat(63)] {
            let text = format!("{MINIMAL}{S3}").replace("orchestrator-files", bucket);
            assert!(load(&text, &s3_env()).is_ok(), "{bucket}");
        }
        for prefix in ["a/../b", "..", "/", "has space", "tr\u{e9}s", "a?b"] {
            let text = format!("{MINIMAL}{S3}").replace("prod/files", &format!("'{prefix}'"));
            assert!(load(&text, &s3_env()).is_err(), "{prefix}");
        }
        for prefix in [
            "files",
            "prod/files",
            "/leading/and/trailing/",
            "a.b_c-d/E9",
        ] {
            let text = format!("{MINIMAL}{S3}").replace("prod/files", &format!("'{prefix}'"));
            assert!(load(&text, &s3_env()).is_ok(), "{prefix}");
        }
        for endpoint in [
            "https://user:pw@h.example.com",
            "https://h.example.com?x=1",
            "minio:9000",
            "https://",
        ] {
            let text = format!("{MINIMAL}{S3}").replace("https://minio.example.com:9000", endpoint);
            assert!(load(&text, &s3_env()).is_err(), "{endpoint}");
        }
        for endpoint in [
            "http://minio:9000",
            "https://s3.eu-central-1.amazonaws.com",
            "http://127.0.0.1:9000/s3",
        ] {
            let text = format!("{MINIMAL}{S3}").replace("https://minio.example.com:9000", endpoint);
            assert!(load(&text, &s3_env()).is_ok(), "{endpoint}");
        }
    }

    #[test]
    fn a_secret_that_is_a_plain_string_never_shows_its_value() {
        let text =
            format!("{MINIMAL}{S3}").replace("{ env: S3_SECRET_ACCESS_KEY }", "hunter2-s3cr3t");
        let errors = render(&load(&text, &s3_env()).unwrap_err());
        assert!(
            errors.contains("artifacts.s3.secretAccessKey: a secret is a reference"),
            "{errors}"
        );
        assert!(!errors.contains("hunter2"), "{errors}");
    }
}

/// Downloads by a redirect to a presigned `GET` (ADR 0058 A1, step 6b): `artifacts.s3.downloads`
/// and `artifacts.s3.presignTtlSecs`.
mod downloads {
    use orch_config::{ArtifactDownloads, DEFAULT_PRESIGN_TTL_SECS};

    use super::*;

    const FILE: &str = "\
artifacts:
  store: s3
  s3:
    bucket: orchestrator-files
    endpoint: http://release-rustfs:9000
    publicEndpoint: https://agentic-files.example.com
    downloads: redirect
    accessKeyId: { env: S3_ACCESS_KEY_ID }
    secretAccessKey: { env: S3_SECRET_ACCESS_KEY }
";

    fn errors(file: &str) -> Vec<String> {
        lines(load(&format!("{MINIMAL}{file}"), &s3_env()))
    }

    fn s3_of(file: &str) -> orch_config::ArtifactsS3 {
        load(&format!("{MINIMAL}{file}"), &s3_env())
            .unwrap()
            .config
            .artifacts
            .unwrap()
            .s3
            .unwrap()
    }

    #[test]
    fn a_file_streams_by_default_with_a_five_minute_url_for_when_it_does_not() {
        let plain = FILE.replace("    downloads: redirect\n", "");
        let s3 = s3_of(&plain);
        assert_eq!(s3.downloads, ArtifactDownloads::Stream);
        assert_eq!(s3.presign_ttl_secs, DEFAULT_PRESIGN_TTL_SECS);
        assert_eq!(DEFAULT_PRESIGN_TTL_SECS, 300);
        // a public endpoint alone (for uploads) redirects nothing: the web fetches a file with
        // `fetch`, and its CSP does not list the files host
        let bare = plain.replace(
            "    publicEndpoint: https://agentic-files.example.com\n",
            "",
        );
        assert_eq!(s3_of(&bare).downloads, ArtifactDownloads::Stream);
    }

    #[test]
    fn redirect_is_chosen_and_shown_and_its_lifetime_is_the_owners_to_change() {
        let s3 = s3_of(FILE);
        assert_eq!(s3.downloads, ArtifactDownloads::Redirect);
        let long = FILE.replace(
            "    downloads: redirect\n",
            "    downloads: redirect\n    presignTtlSecs: 900\n",
        );
        assert_eq!(s3_of(&long).presign_ttl_secs, 900);
        let valid = load(&format!("{MINIMAL}{long}"), &s3_env()).unwrap();
        let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
        assert!(
            shown.contains("downloads: redirect") && shown.contains("presignTtlSecs: 900"),
            "{shown}"
        );
    }

    #[test]
    fn redirect_needs_the_public_endpoint_and_says_which_key() {
        let text = FILE.replace(
            "    publicEndpoint: https://agentic-files.example.com\n",
            "",
        );
        assert_eq!(
            errors(&text),
            [
                "artifacts.s3.downloads: redirect needs artifacts.s3.publicEndpoint: the host the browser is sent to"
            ]
        );
    }

    #[test]
    fn the_lifetime_is_checked_whatever_the_mode_is() {
        // a file that streams has no use for it, and a value out of range is still an error: the
        // key is documented as checked, not as read only by `redirect`
        for mode in ["", "    downloads: stream\n"] {
            let text = FILE.replace(
                "    downloads: redirect\n",
                &format!("{mode}    presignTtlSecs: 20\n"),
            );
            let found = errors(&text);
            assert!(
                found
                    .iter()
                    .any(|l| l.starts_with("artifacts.s3.presignTtlSecs: ")),
                "{mode:?}: {found:?}"
            );
        }
        let ok = FILE.replace(
            "    downloads: redirect\n",
            "    downloads: stream\n    presignTtlSecs: 600\n",
        );
        assert_eq!(s3_of(&ok).presign_ttl_secs, 600);
    }

    #[test]
    fn the_lifetime_has_a_range_and_a_word_that_is_not_a_mode_is_refused() {
        for bad in ["29", "3601", "0"] {
            let text = FILE.replace(
                "    downloads: redirect\n",
                &format!("    downloads: redirect\n    presignTtlSecs: {bad}\n"),
            );
            let found = errors(&text);
            assert!(
                found
                    .iter()
                    .any(|l| l.starts_with("artifacts.s3.presignTtlSecs: ")),
                "{bad}: {found:?}"
            );
        }
        for ok in ["30", "3600"] {
            let text = FILE.replace(
                "    downloads: redirect\n",
                &format!("    downloads: redirect\n    presignTtlSecs: {ok}\n"),
            );
            assert!(load(&format!("{MINIMAL}{text}"), &s3_env()).is_ok(), "{ok}");
        }
        let found = errors(&FILE.replace("downloads: redirect", "downloads: sendfile"));
        assert!(
            found
                .iter()
                .any(|l| l.starts_with("artifacts.s3.downloads")),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|l| l.contains("stream") && l.contains("redirect")),
            "the refusal names the two modes: {found:?}"
        );
    }
}

/// Large files by a presigned upload (ADR 0058): `artifacts.upload` and `artifacts.s3.publicEndpoint`.
mod uploads {
    use orch_config::{DEFAULT_UPLOAD_TTL_SECS, MAX_UPLOAD_BYTES_LIMIT};

    use super::*;

    /// Everything the extension rides on, and a valid `upload`.
    const FILE: &str = "\
server: { surfaces: [agui, thread-tools] }
threadTools: { url: 'http://orchestrator:8080', secret: { env: THREAD_TOOLS_SECRET } }
artifacts:
  store: s3
  maxPerJobBytes: 2147483648
  s3:
    bucket: orchestrator-files
    endpoint: http://release-rustfs:9000
    publicEndpoint: https://agentic-files.example.com
    accessKeyId: { env: S3_ACCESS_KEY_ID }
    secretAccessKey: { env: S3_SECRET_ACCESS_KEY }
  upload: { maxBytes: 1073741824 }
";

    fn env() -> Fake {
        s3_env().env("THREAD_TOOLS_SECRET", LONG)
    }

    fn errors(file: &str) -> Vec<String> {
        lines(load(&format!("{MINIMAL}{file}"), &env()))
    }

    #[test]
    fn a_complete_file_is_valid_and_the_lifetime_defaults_to_five_minutes() {
        let valid = load(&format!("{MINIMAL}{FILE}"), &env()).unwrap();
        let artifacts = valid.config.artifacts.as_ref().unwrap();
        let upload = artifacts.upload.as_ref().unwrap();
        assert_eq!(upload.max_bytes, 1_073_741_824);
        assert_eq!(upload.ttl_secs, DEFAULT_UPLOAD_TTL_SECS);
        assert_eq!(DEFAULT_UPLOAD_TTL_SECS, 300);
        let s3 = artifacts.s3.as_ref().unwrap();
        assert_eq!(
            s3.public_endpoint.as_deref(),
            Some("https://agentic-files.example.com")
        );
        assert_eq!(s3.endpoint.as_deref(), Some("http://release-rustfs:9000"));
        // `--print-config` shows both, and no secret
        let shown = serde_norway::to_string(&valid.config.effective()).unwrap();
        assert!(
            shown.contains("publicEndpoint") && shown.contains("maxBytes"),
            "{shown}"
        );
        assert!(!shown.contains("s3cr3t"), "{shown}");
    }

    #[test]
    fn without_the_section_the_extension_is_off_and_a_public_endpoint_alone_is_fine() {
        let off = FILE.replace("  upload: { maxBytes: 1073741824 }\n", "");
        let valid = load(&format!("{MINIMAL}{off}"), &env()).unwrap();
        assert!(valid.config.artifacts.as_ref().unwrap().upload.is_none());
        // downloads by redirect (ADR 0058, A1) need a public endpoint and no upload
        let plain = FILE
            .replace("  upload: { maxBytes: 1073741824 }\n", "")
            .replace("surfaces: [agui, thread-tools]", "surfaces: [agui]")
            .replace("threadTools: { url: 'http://orchestrator:8080', secret: { env: THREAD_TOOLS_SECRET } }\n", "");
        assert!(load(&format!("{MINIMAL}{plain}"), &env()).is_ok());
        // and the lifetime is the owner's to change
        let long = FILE.replace(
            "maxBytes: 1073741824 }",
            "maxBytes: 1073741824, ttlSecs: 900 }",
        );
        let valid = load(&format!("{MINIMAL}{long}"), &env()).unwrap();
        assert_eq!(
            valid.config.artifacts.unwrap().upload.unwrap().ttl_secs,
            900
        );
    }

    #[test]
    fn the_limits_have_ranges_and_the_size_of_a_file_cannot_pass_what_a_job_keeps() {
        for (bad, key) in [
            ("{ maxBytes: 0 }", "artifacts.upload.maxBytes"),
            ("{ maxBytes: 5368709121 }", "artifacts.upload.maxBytes"),
            (
                "{ maxBytes: 1024, ttlSecs: 29 }",
                "artifacts.upload.ttlSecs",
            ),
            (
                "{ maxBytes: 1024, ttlSecs: 3601 }",
                "artifacts.upload.ttlSecs",
            ),
            ("{}", "artifacts.upload.maxBytes"),
        ] {
            let text = FILE.replace("{ maxBytes: 1073741824 }", bad);
            let found = errors(&text);
            assert!(
                found.iter().any(|l| l.starts_with(&format!("{key}: "))),
                "{bad}: {found:?}"
            );
        }
        assert_eq!(MAX_UPLOAD_BYTES_LIMIT, 5 * 1024 * 1024 * 1024);
        for ok in [
            "{ maxBytes: 1 }",
            "{ maxBytes: 2147483648 }",
            "{ maxBytes: 1024, ttlSecs: 30 }",
            "{ maxBytes: 1024, ttlSecs: 3600 }",
        ] {
            let text = FILE.replace("{ maxBytes: 1073741824 }", ok);
            assert!(load(&format!("{MINIMAL}{text}"), &env()).is_ok(), "{ok}");
        }
        // a file larger than a job may keep could never be kept
        let text = FILE.replace("maxPerJobBytes: 2147483648", "maxPerJobBytes: 1073741823");
        let found = errors(&text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(
                "artifacts.upload.maxBytes: more than artifacts.maxPerJobBytes (1073741823)"
            ),
            "{found:?}"
        );
    }

    #[test]
    fn an_upload_needs_a_store_that_presigns_and_everything_the_extension_rides_on() {
        // the directory store cannot presign a URL
        let fs = "\
server: { surfaces: [agui, thread-tools] }
threadTools: { url: 'http://orchestrator:8080', secret: { env: THREAD_TOOLS_SECRET } }
artifacts: { store: fs, fs: { root: files }, upload: { maxBytes: 1024 } }
";
        assert_eq!(
            errors(fs),
            [
                "artifacts.upload: needs artifacts.store: s3: the directory store cannot presign a URL"
            ]
        );
        // an S3 store with no public endpoint cannot hand an agent a URL it can use
        let no_public = FILE.replace(
            "    publicEndpoint: https://agentic-files.example.com\n",
            "",
        );
        assert_eq!(
            errors(&no_public),
            [
                "artifacts.upload: needs artifacts.s3.publicEndpoint: the host of the presigned URLs, which an agent reaches the bucket at"
            ]
        );
        // no thread tools key and URL: the extension rides on thread-tools/v1
        let no_tools = FILE.replace(
            "threadTools: { url: 'http://orchestrator:8080', secret: { env: THREAD_TOOLS_SECRET } }\n",
            "",
        );
        let found = errors(&no_tools);
        assert!(
            found
                .iter()
                .any(|l| l
                    .starts_with("artifacts.upload: needs threadTools.url and threadTools.secret")),
            "{found:?}"
        );
        // the surface is not mounted: request_upload would be nowhere
        let no_surface = FILE.replace("surfaces: [agui, thread-tools]", "surfaces: [agui]");
        assert_eq!(
            errors(&no_surface),
            [
                "artifacts.upload: needs the thread-tools surface in server.surfaces: request_upload is a tool of its endpoint"
            ]
        );
    }

    #[test]
    fn a_public_endpoint_is_an_https_url_and_http_is_the_developers() {
        for bad in [
            "ftp://files.example.com",
            "https://user:pw@files.example.com",
            "https://files.example.com?x=1",
            "files.example.com",
            "https://",
        ] {
            let text = FILE.replace("https://agentic-files.example.com", bad);
            let found = errors(&text);
            assert!(
                found.iter().any(|l| l.starts_with("artifacts.s3.publicEndpoint: expected an https:// URL")),
                "{bad}: {found:?}"
            );
        }
        // http is fine outside production, with a port and a path prefix
        let dev = FILE.replace(
            "https://agentic-files.example.com",
            "http://127.0.0.1:9000/s3",
        );
        assert!(load(&format!("{MINIMAL}{dev}"), &env()).is_ok());
        // and refused in production, where the URL is a credential on the wire
        let production = "server: { environment: production, surfaces: [agui, thread-tools] }\n";
        let text = FILE
            .replacen(
                "server: { surfaces: [agui, thread-tools] }\n",
                production,
                1,
            )
            .replace(
                "https://agentic-files.example.com",
                "http://files.example.com",
            );
        let found = errors(&text);
        assert!(
            found.iter().any(|l| l.starts_with(
                "artifacts.s3.publicEndpoint: an https:// URL when server.environment is production"
            )),
            "{found:?}"
        );
        // (production also wants a real authentication mode, which this file does not set up)
        assert!(
            !errors(&FILE.replacen(
                "server: { surfaces: [agui, thread-tools] }\n",
                production,
                1
            ))
            .iter()
            .any(|l| l.starts_with("artifacts.s3.publicEndpoint")),
            "https is fine in production"
        );
    }

    #[test]
    fn an_unknown_key_is_refused() {
        let text = FILE.replace(
            "upload: { maxBytes: 1073741824 }",
            "upload: { maxBytes: 1073741824, multipart: true }",
        );
        let found = errors(&text);
        assert!(
            found
                .iter()
                .any(|l| l.starts_with("artifacts.upload.multipart: ")),
            "{found:?}"
        );
    }
}

/// Every rule between keys, in one run.
#[test]
fn every_rule_error_is_listed_at_once() {
    let text = "\
version: 1
server:
  listen: nowhere
  surfaces: [agui, mcp, thread-tools, webhook-generic, webhook-github, agui]
  publicUrl: https://chat.example.com/some/path
database: { url: { env: DATABASE_URL } }
agents:
  registry: { url: 'https://user:pw@r.example.com/agents' }
gate: { maxAttempts: 4, maxAttemptsCap: 3 }
models:
  endpoints:
    default: { baseUrl: ftp://m.example.com }
    Second_One: { baseUrl: https://m.example.com/v1 }
tasks: { title: { endpoint: nowhere, model: m } }
threadTools: { allowedHosts: ['https://x'] }
mcp: { allowedHosts: ['*'], allowedOrigins: ['https://o.example.com/'] }
auth: { devUser: nobody }
";
    let errors = lines(load(text, &minimal_env()));
    let want = [
        "agents.registry.url: expected an absolute http:// or https:// URL with a host and no user name or password, like https://platform.example.com/registry/v1/agents",
        "auth.devUser: expected an e-mail address",
        "gate.maxAttempts: is above gate.maxAttemptsCap",
        "mcp.allowedHosts[0]: not a host name or address, with or without a port (no scheme, path, wildcard or credentials): write orch.example.com or orch.example.com:8443",
        "mcp.allowedOrigins[0]: not an origin: write https://host or https://host:port, with no path",
        "mcp.tokensFile: required when server.surfaces mounts mcp",
        "models.endpoints.Second_One: an endpoint name is a slug: a to z, 0 to 9 and -, 1 to 32 characters",
        "models.endpoints.default.baseUrl: expected an http:// or https:// URL, like https://api.example.com/v1",
        "server.listen: not a socket address like 0.0.0.0:8080",
        "server.publicUrl: must be an origin such as https://chat.example.com: http or https, a host, no credentials, path, query or fragment",
        "server.surfaces[5]: a surface is listed more than once",
        "tasks.title.endpoint: names no endpoint of models.endpoints",
        "threadTools.allowedHosts[0]: not a host name or address, with or without a port (no scheme, path, wildcard or credentials): write orch.example.com or orch.example.com:8443",
        "threadTools.secret: required when server.surfaces mounts thread-tools (in every role)",
        "threadTools.url: required when server.surfaces mounts thread-tools (in every role)",
        "webhooks.generic: required when server.surfaces mounts webhook-generic",
        "webhooks.github: required when server.surfaces mounts webhook-github",
    ];
    assert_eq!(errors, want);
}

#[test]
fn the_cross_key_rules_of_the_thread_tools_and_the_agents() {
    let base = "version: 1\ndatabase: { url: { env: DATABASE_URL } }\n";
    let fake = minimal_env().env("S", LONG);
    for (extra, want) in [
        (
            "agents: { file: a }\nthreadTools: { url: 'http://o:8080' }\n",
            "threadTools.secret: required with threadTools.url: set both or neither",
        ),
        (
            "agents: { file: a }\nthreadTools: { secret: { env: S } }\n",
            "threadTools.url: required with threadTools.secret: set both or neither",
        ),
        (
            "agents: { file: a }\nthreadTools: { previousSecret: { env: S } }\n",
            "threadTools.previousSecret: needs threadTools.secret: the previous key only verifies",
        ),
        (
            "agents: { file: a }\nthreadTools: { url: 'http://u:p@o:8080', secret: { env: S } }\n",
            "threadTools.url: expected an http:// or https:// URL with a host, without credentials, query or fragment",
        ),
        (
            "agents: {}\n",
            "agents.file: required unless agents.registry.url is set (the agents have to come from somewhere)",
        ),
        (
            "agents: { file: a, registry: { url: 'https://r.example.com/agents' } }\nthreadTools: { url: 'http://o:8080', secret: { env: S }, previousSecret: { env: S } }\n",
            "threadTools.previousSecret: is the same as threadTools.secret",
        ),
    ] {
        let text = format!("{base}{extra}");
        let errors = lines(load(&text, &fake));
        assert_eq!(errors, [want], "{extra}");
    }
    // A registry is enough to start without an agents file.
    let ok = format!("{base}agents:\n  registry: {{ url: 'https://r.example.com/agents' }}\n");
    assert!(load(&ok, &fake).is_ok());
}

#[test]
fn a_worker_is_not_asked_for_what_it_would_never_use() {
    // The control plane's webhook secrets are not in a worker's environment: not an error.
    let text = "\
version: 1
server: { role: worker, surfaces: [agui, webhook-generic, webhook-github, mcp] }
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
webhooks:
  generic: { secrets: [{ env: WEBHOOK_GENERIC_SECRET }] }
  github: { secrets: [{ env: WEBHOOK_GITHUB_SECRET }] }
";
    let valid = load(text, &minimal_env()).unwrap();
    assert!(valid.secrets.webhook_generic.is_empty());
    // The same file for a control plane needs them, and says which variable.
    let control = text.replace("role: worker", "role: control-plane");
    let errors = lines(load(&control, &minimal_env()));
    assert!(
        errors.contains(
            &"webhooks.generic.secrets[0]: the environment variable WEBHOOK_GENERIC_SECRET is unset or empty"
                .to_owned()
        ),
        "{errors:?}"
    );
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("mcp.tokensFile: required")),
        "{errors:?}"
    );
}

#[test]
fn an_unmounted_webhook_whose_secret_is_unset_is_not_an_error_but_a_short_one_is() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
webhooks: { github: { secrets: [{ env: GH }] } }
";
    assert!(load(text, &minimal_env()).is_ok(), "not mounted, unset");
    let errors = lines(load(text, &minimal_env().env("GH", "short")));
    assert_eq!(
        errors,
        [
            "webhooks.github.secrets[0]: the secret is shorter than 32 bytes (generate one with `openssl rand -hex 32`)"
        ]
    );
}

#[test]
fn references_that_do_not_resolve_name_the_key_and_the_variable_or_path() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents:
  file: agents.yaml
  registry: { url: 'https://r.example.com/a', token: { file: /run/secrets/none }, agentToken: { file: empty } }
threadTools: { url: 'http://o:8080', secret: { file: big } }
";
    let fake = Fake::default()
        .file("/etc/orchestrator/empty", "\n")
        .file("/etc/orchestrator/big", &"x".repeat(64 * 1024 + 1));
    let errors = lines(load(text, &fake));
    assert_eq!(
        errors,
        [
            "agents.registry.agentToken: the file empty is empty",
            "agents.registry.token: the file /run/secrets/none cannot be read",
            "database.url: the environment variable DATABASE_URL is unset or empty",
            "threadTools.secret: the file big is larger than 64 KiB",
        ]
    );
}

#[test]
fn a_file_secret_loses_one_trailing_newline_and_an_env_secret_is_trimmed() {
    let text = "\
version: 1
database: { url: { file: db } }
agents: { file: agents.yaml }
threadTools: { url: 'http://o:8080', secret: { env: KEY } }
";
    let fake = Fake::default()
        .file("/etc/orchestrator/db", "postgres://x\r\n\n")
        .env("KEY", &format!("  {LONG}\n"));
    let valid = load(text, &fake).unwrap();
    assert_eq!(valid.secrets.database_url.expose(), "postgres://x\r\n");
    assert_eq!(valid.secrets.thread_tools_secret.unwrap().expose(), LONG);
}

#[test]
fn a_thread_tools_key_must_be_long_enough() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
threadTools: { url: 'http://o:8080', secret: { env: KEY } }
";
    let errors = lines(load(text, &minimal_env().env("KEY", "short")));
    assert_eq!(
        errors,
        [
            "threadTools.secret: the secret is shorter than 32 bytes (generate one with `openssl rand -hex 32`)"
        ]
    );
}

/// ADR 0034: "No error carries a value." Every message is built for a file whose values are
/// recognisable, and none of them may appear in what is printed, in any error kind.
#[test]
fn no_error_carries_a_value() {
    const SECRET: &str = "S3CR3T-VALUE-THAT-MUST-NOT-LEAK";
    let files = [
        // Shape errors: a secret pasted where a reference goes, as a number, as an enum value, as
        // the value of an unknown key, in a list.
        format!(
            "version: 1\ndatabase: {{ url: {SECRET}, maxConnections: {SECRET} }}\nagents: {{ file: a }}\n\
             server: {{ role: {SECRET}, listen: 1, surfaces: [{SECRET}] }}\n\
             log: {{ format: {SECRET} }}\nunknown: {SECRET}\nthreadTools: {{ secret: {SECRET} }}\n\
             auth: {{ devUser: [{SECRET}] }}\n"
        ),
        // Rule errors: the same text where a URL, a host, an origin, an e-mail or an address goes.
        format!(
            "version: 1\ndatabase: {{ url: {{ env: DATABASE_URL }} }}\nagents: {{ file: a, registry: {{ url: '{SECRET}' }} }}\n\
             server: {{ listen: {SECRET}, publicUrl: 'https://u:{SECRET}@chat.example.com/{SECRET}' }}\n\
             threadTools: {{ url: 'http://u:{SECRET}@o:8080', allowedHosts: [{SECRET}://x] }}\n\
             mcp: {{ allowedHosts: ['{SECRET}/x'], allowedOrigins: ['https://o.example.com/{SECRET}'] }}\n\
             auth: {{ devUser: {SECRET} }}\n\
             models: {{ endpoints: {{ main: {{ baseUrl: '{SECRET}' }} }} }}\ntasks: {{ title: {{ endpoint: {SECRET}, model: m }} }}\n"
        ),
        // The secret as a key that is repeated, a tag, a syntax error.
        format!("version: 1\nversion: {SECRET}\n"),
        format!("version: 1\ndatabase: !{SECRET} x\n"),
        format!("version: 1\ndatabase: [{SECRET}\n"),
        format!("version: {SECRET}\n"),
        format!("- {SECRET}\n"),
        // A URL read through a reference that is not a URL, and one that is neither text nor a
        // reference.
        "version: 1\ndatabase: { url: { env: DATABASE_URL } }\n\
         models: { endpoints: { a: { baseUrl: { env: SHORT } }, b: { baseUrl: { file: bad } } } }\n"
            .to_owned(),
        format!(
            "version: 1\ndatabase: {{ url: {{ env: DATABASE_URL }} }}\n\
             models: {{ endpoints: {{ a: {{ baseUrl: [{SECRET}] }}, b: {{ baseUrl: {{ env: [{SECRET}] }} }} }} }}\n"
        ),
        // Rules that name a secret: references to unset variables and files, a short key.
        "version: 1\ndatabase: { url: { env: DATABASE_URL } }\nagents: { file: a }\n\
         threadTools: { url: 'http://o:8080', secret: { env: SHORT }, previousSecret: { env: SHORT } }\n"
            .to_owned(),
        // The prompt statement: a secret as its aud (never shown); its key's reference and its
        // chain's path are named, as every reference is.
        format!(
            "version: 1\ndatabase: {{ url: {{ env: DATABASE_URL }} }}\nagents: {{ file: a }}\n\
             promptStatement: {{ aud: '{SECRET}', signer: static, static: {{ key: {{ env: SHORT }}, chain: chain.pem }} }}\n"
        ),
    ];
    let fake = minimal_env()
        .env("SHORT", SECRET)
        .file("/etc/orchestrator/bad", SECRET);
    for text in files {
        let errors = match load(&text, &fake) {
            Ok(_) => panic!("expected errors for {text}"),
            Err(errors) => errors,
        };
        assert!(!errors.is_empty());
        let shown = format!("{} {errors:?}", render(&errors));
        assert!(
            !shown.contains(SECRET),
            "a value reached an error:\n{shown}\nfor:\n{text}"
        );
    }
}

#[test]
fn debug_prints_references_and_never_a_value() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
threadTools: { url: 'http://o:8080', secret: { env: KEY } }
";
    let valid = load(text, &minimal_env().env("KEY", LONG)).unwrap();
    let shown = format!("{valid:?} {:?}", valid.secrets);
    assert!(
        !shown.contains(LONG) && !shown.contains("postgres://u:pw@db/orch"),
        "{shown}"
    );
    assert!(
        shown.contains("{ env: DATABASE_URL }") && shown.contains("{ env: KEY }"),
        "{shown}"
    );
}

#[test]
fn the_validated_configuration_prints_as_yaml_with_references_only() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(
        json["database"]["url"],
        serde_json::json!({ "env": "DATABASE_URL" })
    );
    assert_eq!(json["server"]["surfaces"], serde_json::json!(["agui"]));
    assert!(!json.to_string().contains("postgres://"));
}

const JWT: &str = "\
auth:
  mode: jwt
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [orchestrator-web]
";

#[test]
fn the_default_mode_is_the_proxy_header_and_changes_nothing() {
    use orch_config::{AuthMode, Environment};
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert_eq!(valid.config.auth.mode, AuthMode::ProxyHeader);
    assert!(valid.config.auth.jwt.is_none());
    assert_eq!(valid.config.server.environment, Environment::Development);
    // A development user is still allowed with the header.
    let text = format!("{MINIMAL}auth: {{ devUser: dev@example.com }}\n");
    assert!(load(&text, &minimal_env()).is_ok());
}

#[test]
fn a_jwt_configuration_has_defaults_for_the_user_claim_and_no_roles() {
    use orch_config::AuthMode;
    let valid = load(&format!("{MINIMAL}{JWT}"), &minimal_env()).unwrap();
    let auth = &valid.config.auth;
    assert_eq!(auth.mode, AuthMode::Jwt);
    let jwt = auth.jwt.as_ref().unwrap();
    assert_eq!(jwt.issuer, "https://idp.example/realms/main");
    assert_eq!(jwt.audiences, ["orchestrator-web"]);
    assert_eq!(jwt.user_claim, "email");
    assert!(jwt.jwks_url.is_none() && jwt.roles_claim.is_none());
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json["auth"]["mode"], "jwt");
    assert_eq!(json["auth"]["jwt"]["userClaim"], "email");
}

#[test]
fn every_key_of_the_jwt_section_is_read() {
    let text = format!(
        "{MINIMAL}\
auth:
  mode: jwt_or_proxy_header
  jwt:
    issuer: http://mock-oidc:9000
    audiences: [a, b]
    jwksUrl: http://mock-oidc:9000/keys
    userClaim: preferred_username
    rolesClaim: realm_access.roles
"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    let jwt = valid.config.auth.jwt.unwrap();
    assert_eq!(jwt.audiences, ["a", "b"]);
    assert_eq!(jwt.jwks_url.as_deref(), Some("http://mock-oidc:9000/keys"));
    assert_eq!(jwt.user_claim, "preferred_username");
    assert_eq!(jwt.roles_claim.as_deref(), Some("realm_access.roles"));
}

#[test]
fn the_auth_rules_name_the_key() {
    let cases: [(&str, &str); 12] = [
        (
            "auth: { mode: jwt }",
            "auth.jwt: required when auth.mode is jwt",
        ),
        (
            "auth: { mode: jwt_or_proxy_header }",
            "auth.jwt: required when auth.mode is jwt_or_proxy_header",
        ),
        (
            "auth: { jwt: { issuer: 'https://i.example', audiences: [a] } }",
            "auth.jwt: only with auth.mode jwt, jwt_or_proxy_header or jwt_or_edge: it would silently do nothing",
        ),
        (
            "auth: { mode: jwt, devUser: dev@example.com, jwt: { issuer: 'https://i.example', audiences: [a] } }",
            "auth.devUser: only with auth.mode proxy_header: a development identity beside token validation would let anyone in",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'ftp://i.example', audiences: [a] } }",
            "auth.jwt.issuer: expected an http:// or https:// URL with a host, without credentials, query or fragment, like https://idp.example/realms/main",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'https://u:p@i.example', audiences: [a] } }",
            "auth.jwt.issuer: expected an http:// or https:// URL with a host, without credentials, query or fragment, like https://idp.example/realms/main",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'https://i.example?x=1', audiences: [a] } }",
            "auth.jwt.issuer: expected an http:// or https:// URL with a host, without credentials, query or fragment, like https://idp.example/realms/main",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [' '] } }",
            "auth.jwt.audiences[0]: an audience is not empty",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a], jwksUrl: 'file:///x' } }",
            "auth.jwt.jwksUrl: expected an absolute http:// or https:// URL with a host and no user name or password",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a], userClaim: ' ' } }",
            "auth.jwt.userClaim: a claim name is not empty",
        ),
        (
            "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a], rolesClaim: ' ' } }",
            "auth.jwt.rolesClaim: a claim name is not empty",
        ),
        (
            "auth: { devUser: nobody }",
            "auth.devUser: expected an e-mail address",
        ),
    ];
    for (auth, expected) in cases {
        let errors = lines(load(&format!("{MINIMAL}{auth}\n"), &minimal_env()));
        assert!(errors.iter().any(|l| l == expected), "{auth}\n{errors:?}");
    }
    // An empty list of audiences is a shape error (the schema says at least one).
    let errors = lines(load(
        &format!(
            "{MINIMAL}auth: {{ mode: jwt, jwt: {{ issuer: 'https://i.example', audiences: [] }} }}\n"
        ),
        &minimal_env(),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with("auth.jwt.audiences: ")),
        "{errors:?}"
    );
    // A mode that does not exist is a shape error naming the key.
    let errors = lines(load(
        &format!("{MINIMAL}auth: {{ mode: oidc }}\n"),
        &minimal_env(),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with("auth.mode: ")),
        "{errors:?}"
    );
}

/// ADR 0099 decision 6: `auth.mode: internal` is **no authenticator at all** — every request is
/// the one local user — so it is only a loopback listener, and never a production environment.
/// The message names the address and the missing authenticator, and holds no value of a secret.
#[test]
fn the_internal_mode_is_a_loopback_listener_and_never_production() {
    use orch_config::AuthMode;
    // The loopback literals, IPv4 and IPv6, are what it is for.
    for listen in ["127.0.0.1:8080", "[::1]:8080", "127.0.0.2:9000"] {
        let text =
            format!("{MINIMAL}auth: {{ mode: internal }}\nserver: {{ listen: '{listen}' }}\n");
        let valid = load(&text, &minimal_env()).unwrap();
        assert_eq!(valid.config.auth.mode, AuthMode::Internal, "{listen}");
        assert_eq!(
            serde_json::to_value(valid.config.effective()).unwrap()["auth"]["mode"],
            "internal",
            "{listen}"
        );
    }

    // The default listener is the wildcard: refused, naming the bind and the missing
    // authenticator.
    let errors = lines(load(
        &format!("{MINIMAL}auth: {{ mode: internal }}\n"),
        &minimal_env(),
    ));
    let shown = errors.join("\n");
    assert!(shown.contains("auth.mode"), "{shown}");
    assert!(shown.contains("0.0.0.0:8080"), "{shown}");
    assert!(shown.contains("no authenticator"), "{shown}");

    // A named non-loopback address too.
    let errors = lines(load(
        &format!("{MINIMAL}auth: {{ mode: internal }}\nserver: {{ listen: '192.0.2.10:8080' }}\n"),
        &minimal_env(),
    ));
    assert!(errors.join("\n").contains("192.0.2.10:8080"), "{errors:?}");

    // Production never trusts every request, on any listener.
    let errors = lines(load(
        &format!(
            "{MINIMAL}auth: {{ mode: internal }}\n\
             server: {{ listen: '127.0.0.1:8080', environment: production }}\n"
        ),
        &minimal_env(),
    ));
    let shown = errors.join("\n");
    assert!(
        shown.contains("auth.mode") && shown.contains("production"),
        "{shown}"
    );

    // A token issuer beside a mode that reads no token is refused, as it is with the header.
    let errors = lines(load(
        &format!(
            "{MINIMAL}auth: {{ mode: internal, jwt: {{ issuer: 'https://i.example', audiences: [a] }} }}\n\
             server: {{ listen: '127.0.0.1:8080' }}\n"
        ),
        &minimal_env(),
    ));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("auth.jwt: only with auth.mode")),
        "{errors:?}"
    );

    // The development user is the header's alone.
    let errors = lines(load(
        &format!(
            "{MINIMAL}auth: {{ mode: internal, devUser: dev@example.com }}\n\
             server: {{ listen: '127.0.0.1:8080' }}\n"
        ),
        &minimal_env(),
    ));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("auth.devUser: only with auth.mode proxy_header")),
        "{errors:?}"
    );
}

/// The review of ANR-787 (ADR 0099 decision 6): the broker's run routes are a listener of the same
/// process (ADR 0084 decision 5), and `server.internal.listen` defaults to the wildcard. A mode
/// whose premise is "the loopback only" cannot serve a run-routes port a network reaches, so the
/// key is refused too — naming it, the address and the missing authenticator.
#[test]
fn the_internal_listener_is_loopback_too_when_nothing_authenticates() {
    let env = || minimal_env().env("ORCH_RUN_TOKEN", LONG);
    let file = |listen: Option<&str>, mode: &str| {
        let line = listen
            .map(|listen| format!("    listen: '{listen}'\n"))
            .unwrap_or_default();
        format!(
            "{MINIMAL}auth: {mode}\nserver:\n  listen: '127.0.0.1:8080'\n  internal:\n{line}    \
             token: {{ env: ORCH_RUN_TOKEN }}\n"
        )
    };
    let refused = |listen: Option<&str>| {
        let errors = lines(load(&file(listen, "{ mode: internal }"), &env()));
        errors.join("\n")
    };

    // The default is the wildcard: refused, and the message names the key and the address.
    let shown = refused(None);
    assert!(shown.contains("server.internal.listen"), "{shown}");
    assert!(shown.contains("0.0.0.0:8081"), "{shown}");
    assert!(shown.contains("not loopback"), "{shown}");
    assert!(shown.contains("no authenticator"), "{shown}");
    // A named wildcard too.
    let shown = refused(Some("0.0.0.0:9000"));
    assert!(
        shown.contains("server.internal.listen") && shown.contains("0.0.0.0:9000"),
        "{shown}"
    );

    // A loopback listener is what the mode is for, IPv4 and IPv6.
    for listen in ["127.0.0.1:8081", "[::1]:8081"] {
        let valid = load(&file(Some(listen), "{ mode: internal }"), &env()).unwrap();
        assert_eq!(
            valid.config.server.internal.as_ref().unwrap().listen,
            listen
        );
    }

    // Every other mode is untouched: a deployment's run routes on the cluster network are what
    // the section is for (the broker's tokens are the credential there).
    let jwt = "{ mode: jwt, jwt: { issuer: 'https://idp.example', audiences: [orch] } }";
    let valid = load(&file(None, jwt), &env()).unwrap();
    assert_eq!(
        valid.config.server.internal.as_ref().unwrap().listen,
        "0.0.0.0:8081"
    );
}

/// The review of ANR-787: `internal` answers one user who has no token, so no token's roles. A file
/// that lists `auth.roles` without naming one as `auth.defaultRole` leaves that user with none, and
/// every route but `/api/me` would be a 403 (ADR 0033), so it is refused naming both keys.
#[test]
fn auth_roles_under_an_unauthenticated_mode_needs_a_default_role() {
    let file =
        |auth: &str| format!("{MINIMAL}auth: {auth}\nserver: {{ listen: '127.0.0.1:8080' }}\n");
    let roles = "roles: { reader: { permissions: [thread.read] } }";

    for auth in [
        // a role list and no default role
        format!("{{ mode: internal, {roles} }}"),
        // ... and a default of none, which is the same thing written down
        format!("{{ mode: internal, {roles}, defaultRole: null }}"),
    ] {
        let errors = lines(load(&file(&auth), &minimal_env()));
        let shown = errors.join("\n");
        assert!(shown.contains("auth.roles"), "{auth}: {shown}");
        assert!(shown.contains("auth.defaultRole"), "{auth}: {shown}");
        assert!(shown.contains("local@localhost"), "{auth}: {shown}");
    }

    // Naming one of them is the way to give the local user a role.
    let valid = load(
        &file(&format!(
            "{{ mode: internal, {roles}, defaultRole: reader }}"
        )),
        &minimal_env(),
    )
    .unwrap();
    assert_eq!(
        valid.config.auth.default_role,
        Some(Some("reader".to_owned()))
    );
    // A file with no roles is the built-in user and admin, as ever.
    assert!(load(&file("{ mode: internal }"), &minimal_env()).is_ok());

    // Other modes are untouched: the proxy header carries no roles either, and a deployment
    // names its default there if it wants one (docs/api/config.md, The proxy header).
    let jwt = "{ mode: jwt, jwt: { issuer: 'https://idp.example', audiences: [orch] }, roles: { \
               reader: { permissions: [thread.read] } } }";
    assert!(load(&file(jwt), &minimal_env()).is_ok());
}

/// `auth.mode: jwt` with DPoP and the web's client, every key written.
const BROWSER: &str = "\
auth:
  mode: jwt
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [another-agentic]
  dpop:
    publicOrigins: [https://chat.example.com, 'http://localhost:3000']
    maxAgeSeconds: 30
    futureSkewSeconds: 2
  browser:
    clientId: another-agentic-web
    scope: openid email
";

#[test]
fn the_documented_dpop_example_is_valid() {
    let doc = contract("config");
    let block = yaml_fences(&doc)
        .into_iter()
        .find(|b| b.contains("publicOrigins"))
        .expect("config.md has a block that shows auth.dpop");
    let valid = load(&format!("{MINIMAL}{block}"), &minimal_env()).unwrap();
    assert!(valid.config.auth.dpop.is_some() && valid.config.auth.browser.is_some());
}

#[test]
fn dpop_and_the_browser_client_are_off_by_default() {
    let valid = load(&format!("{MINIMAL}{JWT}"), &minimal_env()).unwrap();
    assert!(valid.config.auth.dpop.is_none() && valid.config.auth.browser.is_none());
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json["auth"].get("dpop").is_none() && json["auth"].get("browser").is_none());
}

#[test]
fn every_key_of_dpop_and_browser_is_read() {
    let valid = load(&format!("{MINIMAL}{BROWSER}"), &minimal_env()).unwrap();
    let dpop = valid.config.auth.dpop.as_ref().unwrap();
    assert_eq!(
        dpop.public_origins,
        ["https://chat.example.com", "http://localhost:3000"]
    );
    assert_eq!((dpop.max_age_seconds, dpop.future_skew_seconds), (30, 2));
    let browser = valid.config.auth.browser.as_ref().unwrap();
    assert_eq!(browser.client_id, "another-agentic-web");
    assert_eq!(browser.scope, "openid email");
}

#[test]
fn dpop_and_the_browser_client_have_their_defaults() {
    let text = format!(
        "{MINIMAL}{JWT}  dpop: {{ publicOrigins: ['https://chat.example.com'] }}\n  browser: {{ clientId: web }}\n"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    let dpop = valid.config.auth.dpop.as_ref().unwrap();
    assert_eq!((dpop.max_age_seconds, dpop.future_skew_seconds), (60, 5));
    assert_eq!(
        valid.config.auth.browser.as_ref().unwrap().scope,
        "openid email profile offline_access"
    );
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json["auth"]["dpop"]["maxAgeSeconds"], 60);
    assert_eq!(json["auth"]["browser"]["clientId"], "web");
}

#[test]
fn the_dpop_and_browser_rules_name_the_key() {
    let jwt = "mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a] }";
    let dpop = "dpop: { publicOrigins: ['https://chat.example.com'] }";
    let cases: Vec<(String, &str)> = vec![
        (
            format!("auth: {{ {dpop} }}"),
            "auth.dpop: only with auth.mode jwt, jwt_or_proxy_header or jwt_or_edge: it would silently do nothing",
        ),
        (
            format!("auth: {{ {jwt}, dpop: {{ publicOrigins: [] }} }}"),
            "auth.dpop.publicOrigins: needs at least 1 item(s)",
        ),
        (
            format!("auth: {{ {jwt}, dpop: {{ maxAgeSeconds: 60 }} }}"),
            "auth.dpop.publicOrigins: required key is missing",
        ),
        (
            format!("auth: {{ {jwt}, dpop: {{ publicOrigins: ['chat.example.com'] }} }}"),
            "auth.dpop.publicOrigins[0]: expected an http:// or https:// origin with a host, without credentials, path, query or fragment, like https://chat.example.com",
        ),
        (
            format!(
                "auth: {{ {jwt}, dpop: {{ publicOrigins: ['https://chat.example.com/app'] }} }}"
            ),
            "auth.dpop.publicOrigins[0]: expected an http:// or https:// origin with a host, without credentials, path, query or fragment, like https://chat.example.com",
        ),
        (
            format!("auth: {{ {jwt}, dpop: {{ publicOrigins: ['https://chat.example.com/'] }} }}"),
            "auth.dpop.publicOrigins[0]: expected an http:// or https:// origin with a host, without credentials, path, query or fragment, like https://chat.example.com",
        ),
        (
            format!(
                "auth: {{ {jwt}, dpop: {{ publicOrigins: ['https://u:p@chat.example.com'] }} }}"
            ),
            "auth.dpop.publicOrigins[0]: expected an http:// or https:// origin with a host, without credentials, path, query or fragment, like https://chat.example.com",
        ),
        (
            format!("auth: {{ {jwt}, dpop: {{ publicOrigins: ['ftp://chat.example.com'] }} }}"),
            "auth.dpop.publicOrigins[0]: expected an http:// or https:// origin with a host, without credentials, path, query or fragment, like https://chat.example.com",
        ),
        (
            format!("auth: {{ {jwt}, {dpop}, browser: {{ clientId: web, scope: '' }} }}"),
            "auth.browser.scope: must not be empty",
        ),
        (
            format!("auth: {{ {jwt}, {dpop}, browser: {{ clientId: web, scope: 'a  b' }} }}"),
            "auth.browser.scope: expected scope tokens separated by single spaces, like \"openid email profile\" (RFC 6749 section 3.3)",
        ),
        (
            format!("auth: {{ {jwt}, {dpop}, browser: {{ clientId: web, scope: 'a\\\"b' }} }}"),
            "auth.browser.scope: expected scope tokens separated by single spaces, like \"openid email profile\" (RFC 6749 section 3.3)",
        ),
        (
            format!("auth: {{ {jwt}, {dpop}, browser: {{ clientId: 'a b' }} }}"),
            "auth.browser.clientId: expected a non-empty client id without spaces",
        ),
        (
            format!("auth: {{ {jwt}, {dpop}, browser: {{ clientId: '' }} }}"),
            "auth.browser.clientId: must not be empty",
        ),
        (
            format!("auth: {{ {jwt}, browser: {{ clientId: web }} }}"),
            "auth.browser: needs auth.dpop: the web's tokens are bound to its key (ADR 0054), and a bound token is refused without it",
        ),
        (
            format!("auth: {{ {dpop}, browser: {{ clientId: web }} }}"),
            "auth.browser: only with auth.mode jwt, jwt_or_proxy_header or jwt_or_edge: the web signs in at the token issuer",
        ),
    ];
    for (auth, expected) in cases {
        let errors = lines(load(&format!("{MINIMAL}{auth}\n"), &minimal_env()));
        assert!(
            errors.iter().any(|l| l == expected),
            "{auth}\nwanted: {expected}\ngot: {errors:#?}"
        );
    }
}

#[test]
fn the_dpop_window_is_bounded() {
    let jwt = "mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a] }";
    for (window, key) in [
        ("maxAgeSeconds: 0", "auth.dpop.maxAgeSeconds"),
        ("maxAgeSeconds: 601", "auth.dpop.maxAgeSeconds"),
        ("futureSkewSeconds: 61", "auth.dpop.futureSkewSeconds"),
        ("futureSkewSeconds: -1", "auth.dpop.futureSkewSeconds"),
    ] {
        let text = format!(
            "{MINIMAL}auth: {{ {jwt}, dpop: {{ publicOrigins: ['https://c.example'], {window} }} }}\n"
        );
        let errors = lines(load(&text, &minimal_env()));
        assert!(
            errors.iter().any(|l| l.starts_with(&format!("{key}: "))),
            "{window}: {errors:?}"
        );
    }
    // The ends are fine, and no skew at all is a choice.
    for window in [
        "maxAgeSeconds: 1",
        "maxAgeSeconds: 600",
        "futureSkewSeconds: 0",
        "futureSkewSeconds: 60",
    ] {
        let text = format!(
            "{MINIMAL}auth: {{ {jwt}, dpop: {{ publicOrigins: ['https://c.example'], {window} }} }}\n"
        );
        assert!(load(&text, &minimal_env()).is_ok(), "{window}");
    }
}

#[test]
fn a_production_process_takes_https_public_origins_and_http_only_for_localhost() {
    let production = |origins: &str| {
        format!(
            "{MINIMAL}server: {{ environment: production }}\n\
auth: {{ mode: jwt, jwt: {{ issuer: 'https://i.example', audiences: [a] }}, dpop: {{ publicOrigins: {origins} }} }}\n"
        )
    };
    for ok in [
        "['https://chat.example.com']",
        "['https://chat.example.com', 'http://localhost:3000']",
        "['http://127.0.0.1:3000']",
        "['http://[::1]:3000']",
    ] {
        assert!(load(&production(ok), &minimal_env()).is_ok(), "{ok}");
    }
    for bad in [
        "['http://chat.example.com']",
        "['http://localhost.example.com']",
        "['http://10.0.0.1']",
    ] {
        let errors = lines(load(&production(bad), &minimal_env()));
        assert!(
            errors.iter().any(|l| l.starts_with("auth.dpop.publicOrigins[0]: an https:// origin when server.environment is production")),
            "{bad}: {errors:?}"
        );
    }
    // Not in production, any http(s) origin is the developer's.
    let development = format!(
        "{MINIMAL}auth: {{ mode: jwt, jwt: {{ issuer: 'https://i.example', audiences: [a] }}, dpop: {{ publicOrigins: ['http://chat.test'] }} }}\n"
    );
    assert!(load(&development, &minimal_env()).is_ok());
}

const ROLES: &str = "\
auth:
  defaultRole: reader
  roles:
    reader: { permissions: [agent.read, thread.read] }
    ops:
      permissions: [agent.read, agent.invoke, thread.read, thread.write, artifact.read, admin]
      scope: { read: own }
      agents: [coder, researcher]
    all-access:
      permissions: [thread.read, thread.write]
      scope: own
    nobody: { permissions: [] }
";

#[test]
fn the_roles_and_the_default_role_are_read() {
    use orch_config::{AuthPermission, AuthScope, AuthScopes};
    let valid = load(&format!("{MINIMAL}{ROLES}"), &minimal_env()).unwrap();
    let auth = &valid.config.auth;
    assert_eq!(auth.default_role, Some(Some("reader".to_owned())));
    let roles = auth.roles.as_ref().unwrap();
    assert_eq!(
        roles.keys().map(String::as_str).collect::<Vec<_>>(),
        ["all-access", "nobody", "ops", "reader"]
    );
    let ops = &roles["ops"];
    assert!(ops.permissions.contains(&AuthPermission::Admin));
    // `scope: { read: own }` leaves writing at `own`.
    assert_eq!(
        ops.scope.as_ref().unwrap().read_write(),
        (AuthScope::Own, AuthScope::Own)
    );
    assert_eq!(
        ops.agents.as_deref(),
        Some(&["coder".to_owned(), "researcher".to_owned()][..])
    );
    assert!(matches!(
        roles["all-access"].scope,
        Some(AuthScopes::Both(AuthScope::Own))
    ));
    assert!(roles["nobody"].permissions.is_empty());
    assert!(roles["reader"].scope.is_none() && roles["reader"].agents.is_none());
    // What was read is what `--print-config` shows.
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json["auth"]["defaultRole"], "reader");
    assert_eq!(json["auth"]["roles"]["ops"]["permissions"][5], "admin");
}

#[test]
fn a_role_may_cap_the_access_tier_and_the_cap_is_what_print_config_shows() {
    use orch_config::AuthTier;
    let text = format!(
        "{MINIMAL}auth:
  roles:
    reader: {{ permissions: [agent.read, agent.invoke, thread.read], maxTier: plan }}
    chat-only:
      permissions: [agent.read, agent.invoke, thread.read, thread.write]
      agents: [chat]
      maxTier: auto
    open: {{ permissions: [thread.read] }}
"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    let roles = valid.config.auth.roles.as_ref().unwrap();
    assert_eq!(roles["reader"].max_tier, Some(AuthTier::Plan));
    assert_eq!(roles["chat-only"].max_tier, Some(AuthTier::Auto));
    assert_eq!(roles["open"].max_tier, None, "absent is no cap");
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json["auth"]["roles"]["chat-only"]["maxTier"], "auto");
    assert!(json["auth"]["roles"]["open"].get("maxTier").is_none());
    // every one of the four is a cap
    for tier in ["plan", "edits", "auto", "bypass"] {
        let text = format!(
            "{MINIMAL}auth: {{ roles: {{ r: {{ permissions: [agent.invoke], maxTier: {tier} }} }} }}\n"
        );
        assert!(load(&text, &minimal_env()).is_ok(), "{tier}");
    }
}

/// ADR 0062: the cap on the network tier, by the rules of the cap on the access tier.
#[test]
fn a_role_may_cap_the_network_tier_and_a_wrong_cap_is_refused_at_its_key() {
    use orch_config::AuthNetworkTier;
    let role = |permission: &str, cap: &str| {
        format!(
            "{MINIMAL}auth: {{ roles: {{ r: {{ permissions: [{permission}], maxNetworkTier: {cap} }} }} }}\n"
        )
    };
    for (word, cap) in [
        ("offline", AuthNetworkTier::Offline),
        ("allow-list", AuthNetworkTier::AllowList),
        ("open", AuthNetworkTier::Open),
    ] {
        let valid = load(&role("agent.invoke", word), &minimal_env()).unwrap();
        assert_eq!(
            valid.config.auth.roles.as_ref().unwrap()["r"].max_network_tier,
            Some(cap)
        );
        let json = serde_json::to_value(valid.config.effective()).unwrap();
        assert_eq!(json["auth"]["roles"]["r"]["maxNetworkTier"], word);
    }
    for bad in ["Open", "allowlist", "plan", "3", "null", "''"] {
        let errors = lines(load(&role("agent.invoke", bad), &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("auth.roles.r.maxNetworkTier: ")),
            "{bad}: {errors:?}"
        );
    }
    let errors = lines(load(&role("thread.read", "open"), &minimal_env()));
    assert!(
        errors.iter().any(|l| l
            .starts_with("auth.roles.r.maxNetworkTier: only with a role that holds agent.invoke")),
        "{errors:?}"
    );
}

#[test]
fn a_cap_that_is_not_one_of_the_four_tiers_is_refused_at_its_key() {
    for bad in [
        "yolo", "Plan", "'plan '", "3", "true", "[plan]", "null", "''",
    ] {
        let text = format!(
            "{MINIMAL}auth: {{ roles: {{ r: {{ permissions: [agent.invoke], maxTier: {bad} }} }} }}\n"
        );
        let errors = lines(load(&text, &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("auth.roles.r.maxTier: ")),
            "{bad}: {errors:?}"
        );
    }
}

#[test]
fn a_cap_on_a_role_that_cannot_invoke_an_agent_is_refused_at_its_key() {
    // it would silently do nothing, as `agents` on a role with no agent permission would
    for permissions in ["[]", "[thread.write]", "[agent.read, thread.read]"] {
        let text = format!(
            "{MINIMAL}auth: {{ roles: {{ r: {{ permissions: {permissions}, maxTier: edits }} }} }}\n"
        );
        let errors = lines(load(&text, &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l
                    .starts_with("auth.roles.r.maxTier: only with a role that holds agent.invoke")),
            "{permissions}: {errors:?}"
        );
    }
}

#[test]
fn without_roles_nothing_is_set_and_the_built_ins_apply() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(valid.config.auth.roles.is_none());
    assert_eq!(valid.config.auth.default_role, None);
    // The built-in roles can be the default, or `null` can mean none.
    for text in [
        "auth: { defaultRole: admin }",
        "auth: { defaultRole: user }",
    ] {
        assert!(
            load(&format!("{MINIMAL}{text}\n"), &minimal_env()).is_ok(),
            "{text}"
        );
    }
}

#[test]
fn a_null_default_role_is_a_value_and_every_other_null_is_an_error() {
    let valid = load(
        &format!("{MINIMAL}auth: {{ defaultRole: null }}\n"),
        &minimal_env(),
    )
    .unwrap();
    assert_eq!(valid.config.auth.default_role, Some(None));
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json["auth"]["defaultRole"].is_null());
    // A key written with nothing after it is still a type error elsewhere.
    let errors = lines(load(
        &format!("{MINIMAL}auth: {{ devUser: null }}\n"),
        &minimal_env(),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with("auth.devUser: ")),
        "{errors:?}"
    );
}

#[test]
fn the_role_rules_name_the_key() {
    let cases: [(&str, &str); 10] = [
        (
            "auth: { defaultRole: wizard }",
            "auth.defaultRole: not one of the roles (user, admin)",
        ),
        (
            "auth: { defaultRole: user, roles: { reader: { permissions: [thread.read] } } }",
            "auth.defaultRole: not one of the roles (reader)",
        ),
        (
            "auth: { roles: {} }",
            "auth.roles: at least one role is needed (leave the key out for the built-in user and admin)",
        ),
        (
            "auth: { roles: { ' padded': { permissions: [] } } }",
            "auth.roles.\" padded\": a role name is not empty and has no space around it",
        ),
        (
            "auth: { roles: { r: { permissions: [thread.read, thread.read] } } }",
            "auth.roles.r.permissions[1]: thread.read is listed twice",
        ),
        (
            "auth: { roles: { r: { permissions: [agent.read], scope: own } } }",
            "auth.roles.r.scope: only with a role that holds thread.read, thread.write or artifact.read: it would silently do nothing",
        ),
        (
            "auth: { roles: { r: { permissions: [thread.read], agents: ['*'] } } }",
            "auth.roles.r.agents: only with a role that holds agent.read or agent.invoke: it would silently do nothing",
        ),
        (
            "auth: { roles: { r: { permissions: [agent.invoke], agents: [] } } }",
            "auth.roles.r.agents: at least one agent id, or \"*\" for every agent",
        ),
        (
            "auth: { roles: { r: { permissions: [agent.invoke], agents: [' '] } } }",
            "auth.roles.r.agents[0]: an agent id is not empty",
        ),
        (
            "auth: { roles: { r: { permissions: [agent.invoke, thread.read] } }, defaultRole: r }",
            "",
        ),
    ];
    for (auth, expected) in cases {
        let result = load(&format!("{MINIMAL}{auth}\n"), &minimal_env());
        if expected.is_empty() {
            assert!(result.is_ok(), "{auth}");
            continue;
        }
        let errors = lines(result);
        assert!(errors.iter().any(|l| l == expected), "{auth}\n{errors:?}");
    }
}

#[test]
fn a_scope_of_any_is_refused_naming_the_key_and_the_decision() {
    // ADR 0039: no role reads or acts on another person's thread. `scope` stays a key of
    // `version: 1`, `own` is accepted in every spelling, and `any` is an error at its own key.
    let refusal = "any is refused: reading or acting on another person's thread is not a \
                   permission (ADR 0039); share the thread instead";
    for (scope, keys) in [
        ("any", vec!["auth.roles.r.scope"]),
        ("{ read: any }", vec!["auth.roles.r.scope.read"]),
        ("{ write: any }", vec!["auth.roles.r.scope.write"]),
        (
            "{ read: any, write: any }",
            vec!["auth.roles.r.scope.read", "auth.roles.r.scope.write"],
        ),
    ] {
        let auth = format!(
            "auth: {{ roles: {{ r: {{ permissions: [thread.read, thread.write], scope: {scope} }} }} }}\n"
        );
        let errors = lines(load(&format!("{MINIMAL}{auth}"), &minimal_env()));
        for key in keys {
            let expected = format!("{key}: {refusal}");
            assert!(errors.contains(&expected), "{scope}\n{errors:?}");
        }
    }
    for scope in ["own", "{ read: own, write: own }", "{ read: own }", "{}"] {
        let auth = format!(
            "auth: {{ roles: {{ r: {{ permissions: [thread.read], scope: {scope} }} }} }}\n"
        );
        assert!(
            load(&format!("{MINIMAL}{auth}"), &minimal_env()).is_ok(),
            "{scope}"
        );
    }
    // The built-in administrator is no exception, and `admin` alone grants no reach.
    let auth = "auth: { roles: { ops: { permissions: [thread.read, admin] } } }\n";
    assert!(load(&format!("{MINIMAL}{auth}"), &minimal_env()).is_ok());
}

#[test]
fn the_shape_of_a_role_is_checked_by_the_schema() {
    for (auth, key) in [
        ("auth: { roles: { r: {} } }", "auth.roles.r.permissions"),
        (
            "auth: { roles: { r: { permissions: [thread.destroy] } } }",
            "auth.roles.r.permissions[0]",
        ),
        (
            "auth: { roles: { r: { permissions: [thread.read], scope: everyone } } }",
            "auth.roles.r.scope",
        ),
        (
            "auth: { roles: { r: { permissions: [thread.read], scope: { read: own, delete: own } } } }",
            "auth.roles.r.scope",
        ),
        (
            "auth: { roles: { r: { permissions: [thread.read], colour: red } } }",
            "auth.roles.r.colour",
        ),
        ("auth: { defaultRole: '' }", "auth.defaultRole"),
        ("auth: { defaultRole: 5 }", "auth.defaultRole"),
    ] {
        let errors = lines(load(&format!("{MINIMAL}{auth}\n"), &minimal_env()));
        assert!(
            errors.iter().any(|l| l.starts_with(&format!("{key}: "))),
            "{auth}\n{errors:?}"
        );
    }
}

#[test]
fn a_production_process_refuses_the_proxy_header() {
    let production =
        |extra: &str| format!("{MINIMAL}server: {{ environment: production }}\n{extra}");
    for text in [production(""), production("auth: { mode: proxy_header }\n")] {
        let errors = lines(load(&text, &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("auth.mode: proxy_header is for a single user")),
            "{errors:?}"
        );
    }
    // Tokens are fine in production, and so is the one release of migration.
    assert!(load(&production(JWT), &minimal_env()).is_ok());
    let migration = production(
        "auth: { mode: jwt_or_proxy_header, jwt: { issuer: 'https://i.example', audiences: [a] } }\n",
    );
    assert!(load(&migration, &minimal_env()).is_ok());
    // In production the issuer's keys come over TLS only.
    let plain = production(
        "auth: { mode: jwt, jwt: { issuer: 'http://i.example', audiences: [a], jwksUrl: 'HTTP://i.example/keys' } }\n",
    );
    let errors = lines(load(&plain, &minimal_env()));
    for key in [
        "auth.jwt.issuer: an https:// URL",
        "auth.jwt.jwksUrl: an https:// URL",
    ] {
        assert!(
            errors.iter().any(|l| l.starts_with(key)),
            "{key}: {errors:?}"
        );
    }
    // The keys may be read at the issuer's in-cluster Service, over plain http, while `iss` stays
    // the public issuer; any other plain-http host is refused.
    let internal = |url: &str| {
        production(&format!(
            "auth: {{ mode: jwt, jwt: {{ issuer: 'https://id.example', audiences: [a], jwksUrl: '{url}' }} }}\n"
        ))
    };
    for good in [
        "http://idp.authz.svc.cluster.local:8100/jwks.json",
        "http://idp.authz.svc:8100/jwks.json",
        "HTTP://Idp.Authz.Svc.Cluster.Local./jwks.json",
        "https://id.example/jwks.json",
    ] {
        assert!(load(&internal(good), &minimal_env()).is_ok(), "{good}");
    }
    for bad in [
        "http://id.example/jwks.json",
        "http://svc/jwks.json",
        "http://idp.svc.example.com/jwks.json",
        "http://evil.svc.cluster.local.example.com/jwks.json",
        "http://10.0.0.5:8100/jwks.json",
        "http://.svc/jwks.json",
    ] {
        let errors = lines(load(&internal(bad), &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("auth.jwt.jwksUrl: an https:// URL")),
            "{bad}: {errors:?}"
        );
    }
    // Development is the default and takes the header.
    let development = format!("{MINIMAL}server: {{ environment: development }}\n");
    assert!(load(&development, &minimal_env()).is_ok());
    let errors = lines(load(
        &format!("{MINIMAL}server: {{ environment: staging }}\n"),
        &minimal_env(),
    ));
    assert!(
        errors.iter().any(|l| l.starts_with("server.environment: ")),
        "{errors:?}"
    );
}

// ---- the endpoints and the tasks (ADR 0035) ------------------------------------------------------

const ENDPOINTS: &str = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
models:
  endpoints:
    default: { baseUrl: 'https://models.example.com/v1', timeoutSecs: 20 }
    small: { baseUrl: 'https://small.example.com/v1' }
";

fn tasks_env() -> Fake {
    minimal_env()
}

/// `reasoningEffort` of an endpoint is one of the Responses API's levels, and absent unless written.
#[test]
fn an_endpoints_reasoning_effort_is_a_level_and_absent_unless_written() {
    let text = ENDPOINTS.replace(
        "small: { baseUrl: 'https://small.example.com/v1' }",
        "small: { baseUrl: 'https://small.example.com/v1', reasoningEffort: none }",
    );
    let valid = load(&text, &tasks_env()).unwrap();
    let endpoints = &valid.config.models.endpoints;
    assert_eq!(
        endpoints["small"].reasoning_effort,
        Some(orch_config::ReasoningEffort::None)
    );
    assert_eq!(endpoints["default"].reasoning_effort, None);

    let loud = ENDPOINTS.replace(
        "small: { baseUrl: 'https://small.example.com/v1' }",
        "small: { baseUrl: 'https://small.example.com/v1', reasoningEffort: loud }",
    );
    let errors = lines(load(&loud, &tasks_env()));
    let found = errors
        .iter()
        .find(|l| l.starts_with("models.endpoints.small.reasoningEffort: "))
        .unwrap_or_else(|| panic!("the key in {errors:#?}"));
    assert!(
        found.contains("not an allowed value (allowed: none, minimal, low"),
        "{found}"
    );
}

#[test]
fn several_named_endpoints_each_with_its_own_timeout() {
    let valid = load(ENDPOINTS, &tasks_env()).unwrap();
    let endpoints = &valid.config.models.endpoints;
    assert_eq!(endpoints.keys().collect::<Vec<_>>(), ["default", "small"]);
    assert_eq!(endpoints["default"].timeout_secs, 20);
    assert_eq!(endpoints["small"].timeout_secs, 20, "the default");
}

#[test]
fn a_model_key_is_refused_for_good_and_the_message_says_why() {
    // an endpoint holds no key and no bearer (ADR 0123): whatever is written at `apiKey`, a
    // reference or a string, the file is refused with the same reason, naming the endpoint
    for written in [
        "{ env: ORCH_MODEL_API_KEY }",
        "plain",
        "{ file: /run/secrets/k }",
    ] {
        let text = format!(
            "version: 1
database: {{ url: {{ env: DATABASE_URL }} }}
agents: {{ file: agents.yaml }}
models:
  endpoints:
    small: {{ baseUrl: 'https://small.example.com/v1', apiKey: {written} }}
"
        );
        let errors = lines(load(&text, &tasks_env()));
        assert_eq!(errors.len(), 1, "{written}: {errors:?}");
        assert!(
            errors[0].starts_with("models.endpoints.small.apiKey: was removed: "),
            "{errors:?}"
        );
        assert!(errors[0].contains("ADR 0123"), "{errors:?}");
        assert!(errors[0].ends_with("remove the key"), "{errors:?}");
    }
}

#[test]
fn a_task_has_its_own_endpoint_model_prompt_and_limits_and_every_default_is_filled_in() {
    let text = format!(
        "{ENDPOINTS}tasks:
  title:
    endpoint: small
    model: small-model
  description:
    endpoint: default
    model: big-model
    system: {{ file: prompts/description.md }}
    maxTokens: 200
    language: french
    maxChars: 250
    recompute: {{ minNewMessages: 6 }}
"
    );
    let fake = tasks_env().file(
        "/etc/orchestrator/prompts/description.md",
        "  Say in two sentences what the person wants.\n\n",
    );
    let valid = load(&text, &fake).unwrap_or_else(|e| panic!("{}", render(&e)));
    let title = valid.config.tasks.title.as_ref().unwrap();
    assert_eq!(
        (title.endpoint.as_str(), title.model.as_str()),
        ("small", "small-model")
    );
    assert_eq!(title.max_tokens, 32);
    assert_eq!(title.language, orch_config::Language::Conversation);
    assert_eq!(title.system, None);
    let description = valid.config.tasks.description.as_ref().unwrap();
    assert_eq!(description.endpoint, "default");
    assert_eq!(description.max_tokens, 200);
    assert_eq!(description.language, orch_config::Language::French);
    assert_eq!(description.max_chars, 250);
    assert_eq!(description.recompute.min_new_messages, 6);
    // the file is read through the resolver, relative to the file's directory, and trimmed
    assert_eq!(valid.prompts.title, None);
    assert_eq!(
        valid.prompts.description.as_deref(),
        Some("Say in two sentences what the person wants.")
    );
    // an unset knob is its default
    let minimal = format!("{ENDPOINTS}tasks:\n  description: {{ endpoint: small, model: m }}\n");
    let valid = load(&minimal, &tasks_env()).unwrap();
    let d = valid.config.tasks.description.as_ref().unwrap();
    assert_eq!(
        (d.max_tokens, d.max_chars, d.recompute.min_new_messages),
        (160, 300, 4)
    );
    assert_eq!(d.language, orch_config::Language::Conversation);
    // and it is shown filled in
    let shown = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(shown["tasks"]["description"]["maxChars"], 300);
    assert_eq!(
        shown["tasks"]["description"]["recompute"]["minNewMessages"],
        4
    );
}

#[test]
fn an_inline_prompt_is_the_text() {
    let text = format!(
        "{ENDPOINTS}tasks:\n  title: {{ endpoint: small, model: m, system: {{ inline: 'Be brief.' }} }}\n"
    );
    let valid = load(&text, &tasks_env()).unwrap();
    assert_eq!(valid.prompts.title.as_deref(), Some("Be brief."));
}

#[test]
fn every_error_of_the_tasks_and_the_endpoints_is_listed_at_once() {
    let text = "\
version: 1
database: { url: { env: DATABASE_URL } }
agents: { file: agents.yaml }
models:
  endpoints:
    default: { baseUrl: 'https://m.example.com/v1' }
    Bad_Name: { baseUrl: 'https://m.example.com/v1' }
    far: { baseUrl: 'ftp://m.example.com' }
tasks:
  title: { endpoint: nowhere, model: m, system: { inline: '   ' } }
  description: { endpoint: also-nowhere, model: m, system: { file: missing.md } }
";
    let errors = lines(load(text, &minimal_env()));
    assert_eq!(
        errors,
        [
            "models.endpoints.Bad_Name: an endpoint name is a slug: a to z, 0 to 9 and -, 1 to 32 characters",
            "models.endpoints.far.baseUrl: expected an http:// or https:// URL, like https://api.example.com/v1",
            "tasks.description.endpoint: names no endpoint of models.endpoints",
            "tasks.description.system: the file missing.md cannot be read",
            "tasks.title.endpoint: names no endpoint of models.endpoints",
            "tasks.title.system: the prompt is empty",
        ]
    );
}

#[test]
fn a_prompt_file_that_is_empty_or_too_long_is_an_error_that_names_the_file() {
    let base = format!(
        "{ENDPOINTS}tasks:\n  title: {{ endpoint: small, model: m, system: {{ file: p.md }} }}\n"
    );
    let empty = tasks_env().file("/etc/orchestrator/p.md", " \n\n ");
    assert_eq!(
        lines(load(&base, &empty)),
        ["tasks.title.system: the file p.md is empty"]
    );
    let long = tasks_env().file(
        "/etc/orchestrator/p.md",
        &"x".repeat(orch_config::MAX_PROMPT_BYTES + 1),
    );
    assert_eq!(
        lines(load(&base, &long)),
        ["tasks.title.system: the file p.md is larger than 4 KiB"]
    );
    let exact = tasks_env().file(
        "/etc/orchestrator/p.md",
        &"x".repeat(orch_config::MAX_PROMPT_BYTES),
    );
    assert!(load(&base, &exact).is_ok());
    // a file that is not UTF-8 is read as an error by the resolver, and is "cannot be read"
    let absent = tasks_env();
    assert_eq!(
        lines(load(&base, &absent)),
        ["tasks.title.system: the file p.md cannot be read"]
    );
}

#[test]
fn the_shape_of_a_task_is_checked_with_the_key_path_and_the_allowed_values() {
    let text = format!(
        "{ENDPOINTS}tasks:
  title:
    endpoint: small
    model: m
    maxTokens: 0
    language: klingon
    system: just text
  description:
    endpoint: small
    model: m
    maxTokens: 2000
    maxChars: 10
    recompute: {{ minNewMessages: 0 }}
    extra: 1
    system: {{ inline: x, file: y }}
  turnSummary: {{ endpoint: small, model: m }}
"
    );
    let errors = lines(load(&text, &tasks_env()));
    let find = |key: &str| {
        errors
            .iter()
            .find(|l| l.starts_with(&format!("{key}: ")))
            .unwrap_or_else(|| panic!("{key} in {errors:#?}"))
            .as_str()
    };
    assert_eq!(
        find("tasks.title.maxTokens"),
        "tasks.title.maxTokens: must be at least 1"
    );
    assert!(
        find("tasks.title.language")
            .contains("not an allowed value (allowed: conversation, english, french")
    );
    assert_eq!(
        find("tasks.title.system"),
        "tasks.title.system: a prompt is `{ inline: TEXT }` or `{ file: PATH }`"
    );
    assert_eq!(
        find("tasks.description.maxTokens"),
        "tasks.description.maxTokens: must be at most 1024"
    );
    assert_eq!(
        find("tasks.description.maxChars"),
        "tasks.description.maxChars: must be at least 40"
    );
    assert_eq!(
        find("tasks.description.recompute.minNewMessages"),
        "tasks.description.recompute.minNewMessages: must be at least 1"
    );
    assert_eq!(
        find("tasks.description.extra"),
        "tasks.description.extra: unknown key"
    );
    assert_eq!(
        find("tasks.description.system"),
        "tasks.description.system: a prompt is `{ inline: TEXT }` or `{ file: PATH }`"
    );
    assert!(find("tasks.turnSummary").contains("reserved for"));
    // the title's maximum is 256 and the description's 1024
    let over =
        format!("{ENDPOINTS}tasks:\n  title: {{ endpoint: small, model: m, maxTokens: 257 }}\n");
    assert_eq!(
        lines(load(&over, &tasks_env())),
        ["tasks.title.maxTokens: must be at most 256"]
    );
}

#[test]
fn a_prompt_is_not_a_value_in_an_error() {
    const SECRET: &str = "S3CR3T-PROMPT-THAT-MUST-NOT-LEAK";
    let text = format!(
        "{ENDPOINTS}tasks:\n  title: {{ endpoint: nowhere-{SECRET}, model: m, system: {{ file: ../{SECRET}.md }} }}\n  description: {{ endpoint: small, model: m, language: {SECRET}, system: [{SECRET}] }}\n"
    );
    let errors = load(&text, &tasks_env()).unwrap_err();
    let shown = format!("{} {errors:?}", render(&errors));
    // a path the file names is shown (as a secret's file is); the endpoint's name and the
    // unknown language are not
    assert!(!shown.contains(&format!("nowhere-{SECRET}")), "{shown}");
    assert!(!shown.contains(&format!("language: {SECRET}")), "{shown}");
    let shape = lines(load(
        &format!(
            "{ENDPOINTS}tasks:\n  description: {{ endpoint: small, model: m, language: {SECRET}, system: [{SECRET}] }}\n"
        ),
        &tasks_env(),
    ));
    assert!(shape.iter().all(|l| !l.contains(SECRET)), "{shape:?}");
}

#[test]
fn the_ui_section_has_its_defaults_and_is_the_only_public_part() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert_eq!(valid.config.ui, orch_config::Ui::default());
    let hidden = format!("{MINIMAL}ui: {{ showDescriptions: false }}\n");
    assert!(
        !load(&hidden, &minimal_env())
            .unwrap()
            .config
            .ui
            .show_descriptions
    );
    let wrong = format!("{MINIMAL}ui: {{ showDescriptions: 'yes', theme: dark }}\n");
    assert_eq!(
        lines(load(&wrong, &minimal_env())),
        [
            "ui.showDescriptions: expected boolean",
            "ui.theme: unknown key"
        ]
    );
    // the effective configuration says it (what --print-config prints)
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(
        json["ui"],
        serde_json::json!({
            "showDescriptions": true,
            "history": { "initialTurns": 12, "pageTurns": 20, "windowed": true },
            "languages": ["en-GB", "fr-FR", "gsw-CH", "fur-IT"]
        })
    );
}

/// ADR 0085: the interface languages a deployment offers, what its file may say, and what the
/// rules refuse. The tags themselves are the core's grammar (`orch_core::locale`), mirrored in
/// `rules.rs`; here the list is the deployment's.
#[test]
fn the_interface_languages_have_their_defaults_and_their_rules() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert_eq!(valid.config.ui.languages, orch_config::DEFAULT_LANGUAGES);
    // an operator's own list, in its order
    let own = format!("{MINIMAL}ui: {{ languages: [fr-FR, de-DE] }}\n");
    let set = load(&own, &minimal_env()).unwrap().config;
    assert_eq!(set.ui.languages, ["fr-FR", "de-DE"]);
    // the boundary the schema names: 32 is a list, 33 is not
    let tags = |n: usize| {
        (1..=n)
            .map(|i| format!("en-{i:03}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let most = format!("{MINIMAL}ui: {{ languages: [{}] }}\n", tags(32));
    assert_eq!(
        load(&most, &minimal_env())
            .unwrap()
            .config
            .ui
            .languages
            .len(),
        32
    );
    let over = format!("{MINIMAL}ui: {{ languages: [{}] }}\n", tags(33));
    assert_eq!(
        lines(load(&over, &minimal_env())),
        ["ui.languages: takes at most 32 item(s)"]
    );
    // an empty list is refused, and so is an entry that is not a tag
    let empty = format!("{MINIMAL}ui: {{ languages: [] }}\n");
    assert_eq!(
        lines(load(&empty, &minimal_env())),
        ["ui.languages: needs at least 1 item(s)"]
    );
    let bad = format!("{MINIMAL}ui: {{ languages: [en-GB, en_CM] }}\n");
    assert_eq!(
        lines(load(&bad, &minimal_env())),
        [
            "ui.languages[1]: not a language tag an interface offers (a language, an optional script and an optional region), like en-GB"
        ]
    );
    // the list is the picker's, so a shape a message may carry but the picker would never send is
    // refused at startup: a variant, a private-use part, an extension, a grandfathered tag
    for tag in ["de-CH-1901", "x-twain", "en-a-bbb", "i-klingon"] {
        let variant = format!("{MINIMAL}ui: {{ languages: [{tag}] }}\n");
        assert_eq!(
            lines(load(&variant, &minimal_env())),
            [
                "ui.languages[0]: not a language tag an interface offers (a language, an optional script and an optional region), like en-GB"
            ],
            "{tag}"
        );
    }
    // subtags are case-insensitive, so `EN-gb` is `en-GB` and a list may not hold both
    let twice = format!("{MINIMAL}ui: {{ languages: [en-GB, EN-gb] }}\n");
    assert_eq!(
        lines(load(&twice, &minimal_env())),
        ["ui.languages[1]: a language is listed more than once"]
    );
}

/// ADR 0059: how the web opens a long thread, and the bounds of a page of history.
#[test]
fn the_history_keys_have_their_defaults_ranges_and_the_cross_rule() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert_eq!(
        (
            valid.config.ui.history.initial_turns,
            valid.config.ui.history.page_turns,
            valid.config.ui.history.windowed
        ),
        (12, 20, true)
    );
    assert_eq!(
        (
            valid.config.server.history.max_turns,
            valid.config.server.history.max_page_bytes
        ),
        (100, 4 * 1024 * 1024)
    );
    let text = format!(
        "{MINIMAL}ui: {{ history: {{ initialTurns: 5, pageTurns: 30, windowed: false }} }}\nserver: {{ history: {{ maxTurns: 50, maxPageBytes: 1048576 }} }}\n"
    );
    let set = load(&text, &minimal_env()).unwrap().config;
    assert_eq!(set.ui.history.initial_turns, 5);
    assert!(!set.ui.history.windowed);
    assert_eq!(set.server.history.max_turns, 50);
    assert_eq!(set.server.history.max_page_bytes, 1_048_576);

    let wrong = format!(
        "{MINIMAL}ui: {{ history: {{ initialTurns: 0, pageTurns: 101, windowed: 'no', extra: 1 }} }}\nserver: {{ history: {{ maxTurns: 1001, maxPageBytes: 10 }} }}\n"
    );
    let errors = lines(load(&wrong, &minimal_env()));
    for want in [
        "ui.history.initialTurns: must be at least 1",
        "ui.history.pageTurns: must be at most 100",
        "ui.history.windowed: expected boolean",
        "ui.history.extra: unknown key",
        "server.history.maxTurns: must be at most 1000",
        "server.history.maxPageBytes: must be at least 65536",
    ] {
        assert!(errors.iter().any(|l| l == want), "{want}: {errors:?}");
    }

    // the web may not ask for more turns than a page may hold
    let over = format!(
        "{MINIMAL}ui: {{ history: {{ initialTurns: 30, pageTurns: 20 }} }}\nserver: {{ history: {{ maxTurns: 25 }} }}\n"
    );
    assert_eq!(
        lines(load(&over, &minimal_env())),
        [
            "ui.history.initialTurns: is above server.history.maxTurns, and the server would refuse it"
        ]
    );
}

/// What `--print-config` prints is a file the loader reads back: a prompt is the mapping it was
/// written as, never a YAML tag.
#[test]
fn the_printed_configuration_reads_back_with_its_tasks() {
    let text = format!(
        "{ENDPOINTS}tasks:\n  title: {{ endpoint: small, model: m, system: {{ file: p.md }} }}\n  description: {{ endpoint: small, model: m, system: {{ inline: 'Be brief.' }}, language: german }}\n"
    );
    let fake = tasks_env().file("/etc/orchestrator/p.md", "Guidance.\n");
    let valid = load(&text, &fake).unwrap();
    let printed = serde_norway::to_string(&valid.config.effective()).unwrap();
    assert!(!printed.contains('!'), "no YAML tag: {printed}");
    assert!(
        printed.contains("file: p.md") && printed.contains("inline: Be brief."),
        "{printed}"
    );
    let again = load(&printed, &fake).unwrap_or_else(|e| panic!("{}\n{printed}", render(&e)));
    assert_eq!(again.config, valid.config.effective());
    assert_eq!(again.prompts, valid.prompts);
}

// ---- sharing (ADR 0040) ---------------------------------------------------------------------

const SHARING_BASE: &str =
    "version: 1\ndatabase: { url: { env: DATABASE_URL } }\nagents: { file: a }\n";

#[test]
fn a_file_with_no_sharing_section_shares_nothing() {
    let valid = load(SHARING_BASE, &minimal_env()).unwrap();
    let sharing = &valid.config.sharing;
    assert_eq!(sharing.mode, orch_config::SharingMode::Disabled);
    assert!(sharing.secret.is_none() && sharing.previous_secret.is_none());
    assert!(sharing.public.is_none() && sharing.rate_limit.is_none());
    assert!(valid.secrets.sharing_secret.is_none());
    // a deployment that names the cap and keeps no secret is the same
    let text = format!("{SHARING_BASE}sharing: {{ mode: disabled }}\n");
    assert!(load(&text, &minimal_env()).is_ok());
}

#[test]
fn a_public_sharing_section_is_read_with_its_defaults() {
    let text = format!(
        "{SHARING_BASE}sharing:\n  mode: public\n  secret: {{ env: SHARING }}\n  previousSecret: {{ file: old }}\n  public: {{ stepIo: true }}\n  rateLimit: {{ perLinkPerSecond: 20 }}\n"
    );
    let fake = minimal_env().env("SHARING", LONG).file(
        "/etc/orchestrator/old",
        &format!("{}\n", LONG.to_uppercase()),
    );
    let valid = load(&text, &fake).unwrap_or_else(|e| panic!("{}", render(&e)));
    let sharing = &valid.config.sharing;
    assert_eq!(sharing.mode, orch_config::SharingMode::Public);
    let public = sharing.public.as_ref().unwrap();
    assert!(public.step_io && !public.files, "files stay off");
    let limit = sharing.rate_limit.as_ref().unwrap();
    assert_eq!(
        (
            limit.per_link_per_second,
            limit.total_per_second,
            limit.streams_per_link,
            limit.streams_total
        ),
        (20, 100, 5, 50),
        "the ADR's starting numbers, except the one that was set"
    );
    assert_eq!(
        valid.secrets.sharing_secret.as_ref().unwrap().expose(),
        LONG
    );
    assert_eq!(
        valid
            .secrets
            .sharing_previous_secret
            .as_ref()
            .unwrap()
            .expose(),
        LONG.to_uppercase()
    );
}

#[test]
fn the_public_limiter_can_keep_its_buckets_in_a_redis_read_by_reference() {
    let public = "sharing:\n  mode: public\n  secret: { env: SHARING }\n  rateLimit:\n";
    let fake = minimal_env().env("SHARING", LONG).env(
        "SHARE_REDIS",
        "rediss://u:test-only-pw@redis.example.test:6379",
    );
    let text = format!(
        "{SHARING_BASE}{public}    backend: redis\n    redis: {{ url: {{ env: SHARE_REDIS }}, cluster: true }}\n"
    );
    let valid = load(&text, &fake).unwrap_or_else(|e| panic!("{}", render(&e)));
    let limit = valid.config.sharing.rate_limit.as_ref().unwrap();
    assert_eq!(limit.backend, orch_config::SharingRateLimitBackend::Redis);
    let redis = limit.redis.as_ref().unwrap();
    assert!(redis.cluster);
    assert_eq!(redis.prefix, "orchestrator:share:");
    assert_eq!(
        valid
            .secrets
            .sharing_rate_limit_redis_url
            .as_ref()
            .unwrap()
            .expose(),
        "rediss://u:test-only-pw@redis.example.test:6379"
    );
    assert!(!format!("{:?}", valid.secrets).contains("test-only-pw"));
    for (extra, want) in [
        (
            "    backend: redis\n",
            "sharing.rateLimit.redis: required with backend `redis`: name the URL of the Redis",
        ),
        (
            "    backend: postgres\n    redis: { url: { env: SHARE_REDIS } }\n",
            "sharing.rateLimit.redis: only with backend `redis`: take it out, or set the backend",
        ),
        (
            "    backend: redis\n    redis: { url: { env: SHARE_REDIS }, prefix: 'a b' }\n",
            "sharing.rateLimit.redis.prefix: 1 to 100 characters with no space, control character or brace, like `orchestrator:lease:`",
        ),
    ] {
        let text = format!("{SHARING_BASE}{public}{extra}");
        assert_eq!(lines(load(&text, &fake)), [want], "{extra}");
    }
}

#[test]
fn the_public_limiter_redis_ca_file_is_read_and_must_hold_a_certificate() {
    let public = "sharing:\n  mode: public\n  secret: { env: SHARING }\n  rateLimit:\n";
    let fake = minimal_env()
        .env("SHARING", LONG)
        .env("SHARE_REDIS", "rediss://redis.example.test:6380")
        .file(
            "/run/secrets/share-redis-ca",
            "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----\n",
        )
        .file(
            "/run/secrets/not-a-ca",
            "-----BEGIN PRIVATE KEY-----\nSECRETBODY\n-----END PRIVATE KEY-----\n",
        );
    let text = |path: &str| {
        format!(
            "{SHARING_BASE}{public}    backend: redis\n    redis: {{ url: {{ env: SHARE_REDIS }}, caFile: {path} }}\n"
        )
    };
    assert!(load(&text("/run/secrets/share-redis-ca"), &fake).is_ok());
    assert_eq!(
        lines(load(&text("/nope/ca.crt"), &fake)),
        ["sharing.rateLimit.redis.caFile: the file /nope/ca.crt cannot be read"]
    );
    assert_eq!(
        lines(load(&text("/run/secrets/not-a-ca"), &fake)),
        [
            "sharing.rateLimit.redis.caFile: the file holds no PEM certificate (-----BEGIN CERTIFICATE-----)"
        ]
    );
}

#[test]
fn every_refusal_of_the_sharing_section_names_the_key() {
    let fake = minimal_env()
        .env("S", LONG)
        .env("OTHER", &LONG.to_uppercase())
        .env("SHORT", "short")
        .env("TOOLS", LONG);
    for (extra, want) in [
        (
            "sharing: { mode: internal }\n",
            "sharing.secret: required unless sharing.mode is disabled (a link is made with it)",
        ),
        (
            "sharing: { mode: public }\n",
            "sharing.secret: required unless sharing.mode is disabled (a link is made with it)",
        ),
        (
            "sharing: { previousSecret: { env: S } }\n",
            "sharing.previousSecret: needs sharing.secret: the previous secret only verifies",
        ),
        (
            "sharing: { mode: internal, secret: { env: S }, public: { files: true } }\n",
            "sharing.public: only with sharing.mode public: it would silently do nothing",
        ),
        (
            "sharing: { mode: internal, secret: { env: S }, rateLimit: { totalPerSecond: 5 } }\n",
            "sharing.rateLimit: only with sharing.mode public: it would silently do nothing",
        ),
        (
            "sharing: { mode: internal, secret: { env: SHORT } }\n",
            "sharing.secret: the secret is shorter than 32 bytes (generate one with `openssl rand -hex 32`)",
        ),
        (
            "sharing: { mode: internal, secret: { env: S }, previousSecret: { env: S } }\n",
            "sharing.previousSecret: is the same as sharing.secret",
        ),
        (
            "threadTools: { url: 'http://o:8080', secret: { env: TOOLS } }\nsharing: { mode: internal, secret: { env: S } }\n",
            "sharing.secret: is the same as threadTools.secret: a link and a tool token are not made with one key",
        ),
        (
            "sharing: { mode: public, secret: { env: S }, rateLimit: { streamsTotal: 0 } }\n",
            "sharing.rateLimit.streamsTotal: must be at least 1",
        ),
    ] {
        let text = format!("{SHARING_BASE}{extra}");
        let errors = lines(load(&text, &fake));
        assert_eq!(errors, [want], "{extra}");
    }
    // a mode nobody knows is refused where it is written
    let text = format!("{SHARING_BASE}sharing: {{ mode: everyone }}\n");
    let errors = lines(load(&text, &fake));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].starts_with("sharing.mode: "), "{errors:?}");
    // and an unknown key of the section
    let text = format!("{SHARING_BASE}sharing: {{ mode: disabled, cap: public }}\n");
    let errors = lines(load(&text, &fake));
    assert!(errors[0].starts_with("sharing.cap: "), "{errors:?}");
}

#[test]
fn a_sharing_secret_that_does_not_resolve_says_which_and_never_what() {
    let text = format!("{SHARING_BASE}sharing: {{ mode: internal, secret: {{ env: NOPE }} }}\n");
    let errors = lines(load(&text, &minimal_env()));
    assert_eq!(
        errors,
        ["sharing.secret: the environment variable NOPE is unset or empty"]
    );
}

/// ADR 0043: `thread.delete` is a permission a role lists to hold; it takes no scope and needs no
/// `thread.write`; and a role that lists its permissions without it does not have it by itself.
#[test]
fn the_thread_delete_permission_is_a_role_s_to_hold_and_takes_no_scope() {
    let text = format!(
        "{SHARING_BASE}auth:\n  roles:\n    reader: {{ permissions: [thread.read, thread.delete] }}\n    keeper: {{ permissions: [thread.read, thread.write] }}\n"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    let roles = valid.config.auth.roles.as_ref().unwrap();
    assert!(
        roles["reader"]
            .permissions
            .contains(&orch_config::AuthPermission::ThreadDelete)
    );
    assert!(
        !roles["keeper"]
            .permissions
            .contains(&orch_config::AuthPermission::ThreadDelete),
        "a role that lists its permissions does not get it by itself"
    );
    assert_eq!(
        orch_config::AuthPermission::ThreadDelete.as_str(),
        "thread.delete"
    );
    // it takes no scope: `scope` needs one of the three that have one
    let text = format!(
        "{SHARING_BASE}auth:\n  roles:\n    eraser: {{ permissions: [thread.delete], scope: own }}\n"
    );
    let errors = lines(load(&text, &minimal_env()));
    assert!(
        errors[0].starts_with("auth.roles.eraser.scope: only with a role that holds"),
        "{errors:?}"
    );
}

#[test]
fn the_thread_share_permission_is_a_role_s_to_hold() {
    let text = format!(
        "{SHARING_BASE}auth:\n  roles:\n    sharer: {{ permissions: [thread.read, thread.write, thread.share] }}\n    plain: {{ permissions: [thread.read] }}\n"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    let roles = valid.config.auth.roles.as_ref().unwrap();
    assert!(
        roles["sharer"]
            .permissions
            .contains(&orch_config::AuthPermission::ThreadShare)
    );
    // it takes no scope: `scope` needs one of the three that have one
    let text = format!(
        "{SHARING_BASE}auth:\n  roles:\n    sharer: {{ permissions: [thread.share], scope: own }}\n"
    );
    let errors = lines(load(&text, &minimal_env()));
    assert!(
        errors[0].starts_with("auth.roles.sharer.scope: only with a role that holds"),
        "{errors:?}"
    );
}

/// The file of the tests of a model endpoint's base URL: one endpoint, the base URL as `{url}`.
fn endpoint_file(url: &str) -> String {
    format!(
        "version: 1\ndatabase: {{ url: {{ env: DATABASE_URL }} }}\nagents: {{ file: agents.yaml }}\n\
         models: {{ endpoints: {{ default: {{ baseUrl: {url} }} }} }}\n"
    )
}

#[test]
fn a_base_url_that_is_written_is_read_as_it_always_was() {
    let valid = load(&endpoint_file("'https://m.example.com/v1'"), &minimal_env()).unwrap();
    assert_eq!(
        valid.config.models.endpoints["default"].base_url,
        orch_config::UrlRef::Literal("https://m.example.com/v1".to_owned())
    );
    assert_eq!(
        valid.model_base_url("default"),
        Some("https://m.example.com/v1")
    );
    assert!(valid.secrets.model_base_urls.is_empty());
    assert_eq!(valid.model_base_url("nowhere"), None);
}

#[test]
fn a_base_url_is_read_from_an_environment_variable() {
    let fake = minimal_env().env("MODEL_BASE_URL", "  https://gateway.example.com/v1\n");
    let valid = load(&endpoint_file("{ env: MODEL_BASE_URL }"), &fake).unwrap();
    assert_eq!(
        valid.config.models.endpoints["default"].base_url,
        orch_config::UrlRef::Ref(orch_config::SecretRef::Env("MODEL_BASE_URL".to_owned()))
    );
    assert_eq!(
        valid.model_base_url("default"),
        Some("https://gateway.example.com/v1")
    );
    // what is shown of it is the reference, never the address
    let shown = format!("{:?}", valid.secrets);
    assert!(shown.contains("{ env: MODEL_BASE_URL }"), "{shown}");
    assert!(!shown.contains("gateway.example.com"), "{shown}");
}

#[test]
fn a_base_url_in_an_unset_variable_is_an_error_that_names_the_key() {
    let errors = lines(load(
        &endpoint_file("{ env: MODEL_BASE_URL }"),
        &minimal_env(),
    ));
    assert_eq!(
        errors,
        [
            "models.endpoints.default.baseUrl: the environment variable MODEL_BASE_URL is unset or empty"
        ]
    );
    let blank = minimal_env().env("MODEL_BASE_URL", "  ");
    assert_eq!(
        lines(load(&endpoint_file("{ env: MODEL_BASE_URL }"), &blank)),
        errors
    );
}

#[test]
fn a_base_url_is_read_from_a_file_and_loses_one_trailing_newline() {
    let fake = minimal_env().file(
        "/run/secrets/orchestrator/model-base-url",
        "https://gateway.example.com/v1\n",
    );
    let valid = load(
        &endpoint_file("{ file: /run/secrets/orchestrator/model-base-url }"),
        &fake,
    )
    .unwrap();
    assert_eq!(
        valid.model_base_url("default"),
        Some("https://gateway.example.com/v1")
    );
    // a relative path is relative to the directory of the file, as for every reference
    let fake = minimal_env().file("/etc/orchestrator/url", "http://gateway:8080/v1");
    let valid = load(&endpoint_file("{ file: url }"), &fake).unwrap();
    assert_eq!(
        valid.model_base_url("default"),
        Some("http://gateway:8080/v1")
    );
    // a file that is not there, or is empty
    assert_eq!(
        lines(load(&endpoint_file("{ file: gone }"), &minimal_env())),
        ["models.endpoints.default.baseUrl: the file gone cannot be read"]
    );
    let fake = minimal_env().file("/etc/orchestrator/url", "\n");
    assert_eq!(
        lines(load(&endpoint_file("{ file: url }"), &fake)),
        ["models.endpoints.default.baseUrl: the file url is empty"]
    );
}

#[test]
fn a_base_url_that_was_read_is_held_to_the_rule_of_a_written_one() {
    const WANT: &str = "models.endpoints.default.baseUrl: expected an http:// or https:// URL, like https://api.example.com/v1";
    for read in [
        "ftp://gateway.example.com",
        "gateway.example.com/v1",
        "not a url",
    ] {
        let fake = minimal_env().env("MODEL_BASE_URL", read);
        let errors = lines(load(&endpoint_file("{ env: MODEL_BASE_URL }"), &fake));
        assert_eq!(errors, [WANT], "read {read:?}");
        let fake = minimal_env().file("/etc/orchestrator/url", read);
        let errors = lines(load(&endpoint_file("{ file: url }"), &fake));
        assert_eq!(errors, [WANT], "read {read:?}");
    }
    // and the written one is refused as before
    assert_eq!(
        lines(load(
            &endpoint_file("'ftp://m.example.com'"),
            &minimal_env()
        )),
        [WANT]
    );
}

#[test]
fn a_base_url_that_is_neither_text_nor_a_reference_is_a_shape_error() {
    let errors = lines(load(&endpoint_file("[a]"), &minimal_env()));
    assert_eq!(
        errors,
        [
            "models.endpoints.default.baseUrl: a URL is written as text, or read through a reference: `{ env: NAME }` or `{ file: PATH }`"
        ]
    );
    let errors = lines(load(&endpoint_file("{ inline: x }"), &minimal_env()));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("models.endpoints.default.baseUrl: a URL is written as text"),
        "{errors:?}"
    );
}

#[test]
fn a_base_url_reference_survives_the_effective_configuration() {
    let fake = minimal_env().env("MODEL_BASE_URL", "https://gateway.example.com/v1");
    let valid = load(&endpoint_file("{ env: MODEL_BASE_URL }"), &fake).unwrap();
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(
        json["models"]["endpoints"]["default"]["baseUrl"],
        serde_json::json!({ "env": "MODEL_BASE_URL" })
    );
}

/// What a production file needs besides (a token issuer: production refuses the identity header).
const PRODUCTION_AUTH: &str =
    "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a] } }\n";

#[test]
fn cors_is_off_by_default_and_reads_its_origins() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(valid.config.server.cors.is_none());
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json["server"].get("cors").is_none());

    let text = format!(
        "{MINIMAL}server:\n  environment: production\n  cors:\n    allowedOrigins: ['tauri://localhost', 'http://tauri.localhost', 'https://tauri.localhost', 'http://127.0.0.1:1420', 'https://chat.example.com', 'https://chat.example.com:8443', 'https://xn--bcher-kva.example']\n{PRODUCTION_AUTH}"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    assert_eq!(
        valid.config.server.cors.as_ref().unwrap().allowed_origins,
        [
            "tauri://localhost",
            "http://tauri.localhost",
            "https://tauri.localhost",
            "http://127.0.0.1:1420",
            "https://chat.example.com",
            "https://chat.example.com:8443",
            "https://xn--bcher-kva.example"
        ]
    );
}

#[test]
fn a_cors_origin_is_one_exact_origin_and_never_a_wildcard() {
    let shape = "server.cors.allowedOrigins[0]: expected one exact origin, scheme://host[:port], with no path, query, fragment, credentials or trailing slash, like tauri://localhost; never * or null; an http(s) one as a browser sends it: lower case, no default port, the host in ASCII";
    for bad in [
        "'*'",
        "'null'",
        "'https://chat.example.com/'",
        "'https://chat.example.com/app'",
        "'https://chat.example.com?x=1'",
        "'https://chat.example.com#x'",
        "'https://u:p@chat.example.com'",
        "'chat.example.com'",
        "'https://*.example.com'",
        "' https://chat.example.com'",
        // what a browser never sends as an `Origin`: it would match no request
        "'HTTPS://chat.example.com'",
        "'https://Chat.Example.com'",
        "'https://chat.example.com:443'",
        "'http://127.0.0.1:80'",
        "'https://bücher.example'",
    ] {
        let text = format!("{MINIMAL}server:\n  cors:\n    allowedOrigins: [{bad}]\n");
        let errors = lines(load(&text, &minimal_env()));
        assert!(errors.iter().any(|l| l == shape), "{bad}: {errors:#?}");
    }
    let empty = lines(load(
        &format!("{MINIMAL}server:\n  cors:\n    allowedOrigins: []\n"),
        &minimal_env(),
    ));
    assert!(
        empty
            .iter()
            .any(|l| l.starts_with("server.cors.allowedOrigins: ")),
        "{empty:#?}"
    );
    let twice = lines(load(
        &format!(
            "{MINIMAL}server:\n  cors:\n    allowedOrigins: ['tauri://localhost', 'tauri://localhost']\n"
        ),
        &minimal_env(),
    ));
    assert!(
        twice
            .iter()
            .any(|l| l == "server.cors.allowedOrigins[1]: an origin is listed more than once"),
        "{twice:#?}"
    );
}

#[test]
fn a_production_cors_origin_is_https_or_an_apps_own_or_local() {
    let text = format!(
        "{MINIMAL}server:\n  environment: production\n  cors:\n    allowedOrigins: ['http://chat.example.com']\n{PRODUCTION_AUTH}"
    );
    let errors = lines(load(&text, &minimal_env()));
    assert!(
        errors.iter().any(|l| l
            == "server.cors.allowedOrigins[0]: an https:// (or an app's own) origin when server.environment is production: http:// only for localhost, a loopback address or a name under .localhost"),
        "{errors:#?}"
    );
    let dev =
        format!("{MINIMAL}server:\n  cors:\n    allowedOrigins: ['http://chat.example.com']\n");
    assert!(load(&dev, &minimal_env()).is_ok());
}

#[test]
fn min_client_version_is_off_by_default_and_reads_dotted_numbers() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(valid.config.server.min_client_version.is_none());
    let text = format!("{MINIMAL}server:\n  minClientVersion: '2.1.0'\n");
    let valid = load(&text, &minimal_env()).unwrap();
    assert_eq!(
        valid.config.server.min_client_version.as_deref(),
        Some("2.1.0")
    );
    for bad in ["", "v2", "2.1-beta", "1.2.3.4.5", "2..1", "1234567890"] {
        let text = format!("{MINIMAL}server:\n  minClientVersion: '{bad}'\n");
        assert!(load(&text, &minimal_env()).is_err(), "{bad:?}");
    }
}

#[test]
fn base_path_is_the_root_by_default_and_reads_a_path() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(valid.config.server.base_path.is_none());
    assert_eq!(valid.config.route_prefix(), "");
    for (given, prefix) in [
        ("/", ""),
        ("/chat", "/chat"),
        ("/agentic/v1", "/agentic/v1"),
        ("/a-b.c_d~e", "/a-b.c_d~e"),
    ] {
        let text = format!("{MINIMAL}server:\n  basePath: '{given}'\n");
        let valid = load(&text, &minimal_env()).unwrap();
        assert_eq!(valid.config.server.base_path.as_deref(), Some(given));
        assert_eq!(valid.config.route_prefix(), prefix, "{given}");
    }
}

#[test]
fn a_base_path_the_router_cannot_nest_is_refused_by_its_key_alone() {
    for bad in [
        "",
        "chat",
        "/chat/",
        "//chat",
        "/chat//api",
        "/./chat",
        "/chat/..",
        "/chat?x=1",
        "/chat#top",
        "/ch%61t",
        "/ch at",
        "/chät",
        "/{chat}",
        "/*rest",
    ] {
        let text = format!("{MINIMAL}server:\n  basePath: '{bad}'\n");
        let errors = lines(load(&text, &minimal_env()));
        assert_eq!(errors.len(), 1, "{bad:?}: {errors:?}");
        assert!(
            errors[0].starts_with("server.basePath: expected / or a path"),
            "{bad:?}: {errors:?}"
        );
    }
    // the error names the key and never quotes the value
    let text = format!("{MINIMAL}server:\n  basePath: '/SENTINEL/'\n");
    let errors = lines(load(&text, &minimal_env()));
    assert!(!errors[0].contains("SENTINEL"), "{errors:?}");
    let long = format!("/{}", "a".repeat(256));
    let text = format!("{MINIMAL}server:\n  basePath: '{long}'\n");
    assert!(load(&text, &minimal_env()).is_err());
}

#[test]
fn signing_clients_are_read_and_default_to_none() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(valid.config.auth.signing_clients.is_empty());
    let text = format!("{MINIMAL}{ORIGIN}{JWT}  signingClients: [desktop, ios, android]\n");
    let valid = load(&text, &minimal_env()).unwrap();
    assert_eq!(
        valid.config.auth.signing_clients,
        ["desktop", "ios", "android"]
    );
}

#[test]
fn signing_client_rules_name_their_key_and_quote_nothing() {
    let text = format!(
        "{MINIMAL}{JWT}  dpop: {{ publicOrigins: ['https://chat.example.com'] }}\n  \
         browser: {{ clientId: web-client }}\n  \
         signingClients: [desktop, desktop, 'has space', '']\n"
    );
    let errors = lines(load(&text, &minimal_env()));
    let want = [
        "auth.signingClients[1]: a client is listed more than once",
        "auth.signingClients[2]: expected a client id: 1 to 256 printable characters, no space",
        "auth.signingClients[3]: expected a client id: 1 to 256 printable characters, no space",
    ];
    for line in want {
        assert!(errors.iter().any(|l| l == line), "{line}\n{errors:?}");
    }
    assert!(
        errors.iter().all(|l| !l.contains("has space")),
        "{errors:?}"
    );
}

/// The web signs like the other clients (the owner's decision of 2026-12-03).
#[test]
fn the_web_client_may_be_a_signing_client() {
    let text = format!(
        "{MINIMAL}{ORIGIN}{JWT}  dpop: {{ publicOrigins: ['https://chat.example.com'] }}\n  \
         browser: {{ clientId: web-client }}\n  signingClients: [desktop, web-client]\n"
    );
    let valid = load(&text, &minimal_env()).unwrap();
    assert_eq!(valid.config.auth.signing_clients, ["desktop", "web-client"]);
}

const ORIGIN: &str = "server: { publicOrigin: 'https://chat.example.com' }\n";

#[test]
fn signing_clients_with_no_public_origin_do_not_start() {
    // Fail closed: the audience of a signed prompt is configured, never read from a request.
    let want = "server.publicOrigin: required when auth.signingClients lists a client: it is the \
                audience a signed prompt is made for, which is never taken from a request";
    for server in ["", "server: { publicOrigin: '' }\n"] {
        let text = format!("{MINIMAL}{server}{JWT}  signingClients: [desktop]\n");
        let errors = lines(load(&text, &minimal_env()));
        assert!(errors.iter().any(|l| l == want), "{server:?}: {errors:?}");
    }
}

#[test]
fn with_no_signing_client_the_public_origin_may_be_absent() {
    for text in [
        MINIMAL.to_owned(),
        format!("{MINIMAL}{JWT}"),
        format!("{MINIMAL}{JWT}  signingClients: []\n"),
        format!("{MINIMAL}server: {{ publicOrigin: '' }}\n{JWT}"),
    ] {
        let valid = load(&text, &minimal_env()).unwrap();
        assert!(
            valid
                .config
                .server
                .public_origin
                .is_none_or(|origin| origin.is_empty()),
            "{text}"
        );
    }
}

#[test]
fn a_public_origin_is_written_in_its_normal_form() {
    let with = |origin: &str| format!("{MINIMAL}server: {{ publicOrigin: '{origin}' }}\n");
    for ok in [
        "https://chat.example.com",
        "https://chat.example.com:8443",
        "http://127.0.0.1:8080",
        "http://[::1]:8080",
        "https://xn--bcher-kva.example",
    ] {
        assert!(load(&with(ok), &minimal_env()).is_ok(), "{ok}");
    }
    for bad in [
        "https://chat.example.com/",
        "https://chat.example.com/api",
        "https://chat.example.com:443",
        "http://chat.example.com:80",
        "https://Chat.example.com",
        "HTTPS://chat.example.com",
        "https://bücher.example",
        "https://user@chat.example.com",
        "https://chat.example.com?a=1",
        "https://chat.example.com#a",
        " https://chat.example.com",
        "tauri://localhost",
        "chat.example.com",
    ] {
        let errors = lines(load(&with(bad), &minimal_env()));
        assert!(
            errors.iter().any(
                |l| l.starts_with("server.publicOrigin: expected an origin in its normal form")
            ),
            "{bad}: {errors:?}"
        );
    }
}

#[test]
fn a_production_process_takes_a_plain_http_public_origin_only_for_the_loopback() {
    let production = |origin: &str| {
        format!("{MINIMAL}server: {{ environment: production, publicOrigin: '{origin}' }}\n{JWT}")
    };
    for ok in ["https://chat.example.com", "http://localhost:8080"] {
        assert!(load(&production(ok), &minimal_env()).is_ok(), "{ok}");
    }
    let errors = lines(load(&production("http://chat.example.com"), &minimal_env()));
    assert!(
        errors.iter().any(|l| l.starts_with(
            "server.publicOrigin: an https:// origin when server.environment is production"
        )),
        "{errors:?}"
    );
}

/// The orchestrator signs no statement of its own (the owner's decision of 2026-12-03): the
/// `promptStatement` section is gone, and a file that still has it is refused, never ignored.
#[test]
fn a_prompt_statement_section_is_refused() {
    let text = format!(
        "{MINIMAL}promptStatement:\n  aud: https://gateway.example.com\n  signer: static\n"
    );
    let errors = lines(load(&text, &minimal_env()));
    assert!(
        errors.iter().any(|l| l.contains("promptStatement")),
        "{errors:?}"
    );
}

/// `auth.mode: jwt_or_edge`: a token when the request has one, the edge's stamp otherwise.
const EDGE: &str = "\
auth:
  mode: jwt_or_edge
  jwt:
    issuer: https://idp.example/realms/main
    audiences: [orchestrator]
    userClaim: sub
";

#[test]
fn the_documented_edge_example_is_valid() {
    use orch_config::AuthMode;
    let doc = contract("config");
    let block = yaml_fences(&doc)
        .into_iter()
        .find(|b| b.contains("mode: jwt_or_edge"))
        .expect("config.md has a block that shows auth.mode jwt_or_edge");
    let valid = load(&format!("{MINIMAL}{block}"), &minimal_env()).unwrap();
    assert_eq!(valid.config.auth.mode, AuthMode::JwtOrEdge);
    assert_eq!(
        valid.config.auth.default_role,
        Some(Some("orchestrator".to_owned()))
    );
}

#[test]
fn the_edge_modes_are_off_by_default() {
    use orch_config::AuthMode;
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(!valid.config.auth.mode.reads_edge());
    for mode in [
        AuthMode::ProxyHeader,
        AuthMode::Jwt,
        AuthMode::JwtOrProxyHeader,
    ] {
        assert!(!mode.reads_edge(), "{mode:?}");
    }
    let valid = load(&format!("{MINIMAL}{EDGE}"), &minimal_env()).unwrap();
    assert!(valid.config.auth.mode.reads_tokens() && valid.config.auth.mode.reads_edge());
}

/// `auth.edge.trustedPeers` is gone (ADR 0122, a hard cutover): the network decides who reaches the
/// listener that reads the stamp, and a file that still lists peers is refused, never half-read.
#[test]
fn the_trusted_peers_of_before_are_an_unknown_key() {
    for auth in [
        "auth: { mode: edge, edge: { trustedPeers: ['10.42.0.0/16'] } }",
        "auth: { mode: jwt, jwt: { issuer: 'https://i.example', audiences: [a] }, edge: { trustedPeers: ['10.42.0.0/16'] } }",
        "auth: { edge: {} }",
    ] {
        let errors = lines(load(&format!("{MINIMAL}{auth}\n"), &minimal_env()));
        assert!(
            errors.iter().any(|l| l == "auth.edge: unknown key"),
            "{auth}: {errors:?}"
        );
    }
}

#[test]
fn edge_is_a_mode_without_a_token_issuer() {
    let auth = "auth: { mode: edge, roles: { o: { permissions: [agent.read, thread.read], scope: own, agents: ['*'] } }, defaultRole: o }\n";
    let valid = load(&format!("{MINIMAL}{auth}"), &minimal_env()).unwrap();
    assert!(valid.config.auth.jwt.is_none());
    // and it is allowed in production, which is its place
    let production = format!("{MINIMAL}server:\n  environment: production\n{auth}");
    assert!(load(&production, &minimal_env()).is_ok());
}

#[test]
fn the_edge_rules_name_the_key() {
    let errors = lines(load(
        &format!(
            "{MINIMAL}auth: {{ mode: jwt_or_edge, jwt: {{ issuer: 'https://i.example', audiences: [a] }} }}\n"
        ),
        &minimal_env(),
    ));
    let expected = "auth.jwt.userClaim: must be sub with auth.mode jwt_or_edge: the edge names a person by the provider's sub, and a token that named them by another claim would make one person two owners";
    assert!(
        errors.iter().any(|l| l == expected),
        "wanted: {expected}\ngot: {errors:#?}"
    );
    // the default role of an edge mode never holds admin: the edge stamps no role yet
    for auth in [
        "auth: { mode: edge, defaultRole: admin }",
        "auth: { mode: edge, roles: { boss: { permissions: [admin, agent.read] } }, defaultRole: boss }",
    ] {
        let errors = lines(load(&format!("{MINIMAL}{auth}\n"), &minimal_env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("auth.defaultRole: must not hold admin with an edge mode")),
            "{auth}: {errors:?}"
        );
    }
}

#[test]
fn the_person_the_edge_names_is_the_providers_sub() {
    // The meter and the provisioner ask that every person's id is the provider's sub (ADR 0108): the
    // edge's mode is one, and so is jwt_or_edge with `userClaim: sub` (the rule above makes it so).
    let text = format!("{MINIMAL}{EDGE}");
    assert!(load(&text, &minimal_env()).is_ok());
}

#[test]
fn the_chat_section_takes_parts_unless_it_says_not() {
    // ADR 0128 (amended): parts of a message are on, and a deployment may switch them off
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert_eq!(valid.config.chat, orch_config::Chat::default());
    assert!(valid.config.chat.parts);
    let on = load(
        &format!("{MINIMAL}chat: {{ parts: true }}\n"),
        &minimal_env(),
    )
    .unwrap();
    assert!(on.config.chat.parts);
    let off = load(
        &format!("{MINIMAL}chat: {{ parts: false }}\n"),
        &minimal_env(),
    )
    .unwrap();
    assert!(!off.config.chat.parts);
    let empty = load(&format!("{MINIMAL}chat: {{}}\n"), &minimal_env()).unwrap();
    assert!(empty.config.chat.parts);
    // a key it does not know is refused, naming the key
    let wrong = lines(load(
        &format!("{MINIMAL}chat: {{ part: true }}\n"),
        &minimal_env(),
    ));
    assert!(wrong.iter().any(|l| l.contains("chat")), "{wrong:?}");
}

#[test]
fn follow_roles_defaults_to_seven_days_and_reads_its_age() {
    let valid = load(MINIMAL, &minimal_env()).unwrap();
    assert!(valid.config.auth.follow_roles.is_none());
    let text = format!("{MINIMAL}{JWT}").replace(
        "audiences: [orchestrator-web]\n",
        "audiences: [orchestrator-web]\n    rolesClaim: realm_access.roles\n",
    );
    // the section with no key: the default
    let defaulted = load(&format!("{text}  followRoles: {{}}\n"), &minimal_env()).unwrap();
    assert_eq!(
        defaulted.config.auth.follow_roles.unwrap().max_age_hours,
        168
    );
    let set = load(
        &format!("{text}  followRoles: {{ maxAgeHours: 24 }}\n"),
        &minimal_env(),
    )
    .unwrap();
    assert_eq!(set.config.auth.follow_roles.unwrap().max_age_hours, 24);
}

#[test]
fn follow_roles_rules_name_their_key() {
    let with_claim = format!("{MINIMAL}{JWT}").replace(
        "audiences: [orchestrator-web]\n",
        "audiences: [orchestrator-web]\n    rolesClaim: groups\n",
    );
    for age in ["0", "721"] {
        let errors = lines(load(
            &format!("{with_claim}  followRoles: {{ maxAgeHours: {age} }}\n"),
            &minimal_env(),
        ));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("auth.followRoles.maxAgeHours")),
            "{age}: {errors:?}"
        );
    }
    for age in ["1", "720"] {
        assert!(
            load(
                &format!("{with_claim}  followRoles: {{ maxAgeHours: {age} }}\n"),
                &minimal_env()
            )
            .is_ok(),
            "{age}"
        );
    }
    // without a roles claim a deployment cannot know roles: refused, so that it does not silently do nothing
    let errors = lines(load(
        &format!("{MINIMAL}{JWT}  followRoles: {{ maxAgeHours: 24 }}\n"),
        &minimal_env(),
    ));
    assert!(
        errors
            .iter()
            .any(|l| l.starts_with("auth.followRoles: needs auth.jwt.rolesClaim")),
        "{errors:?}"
    );
}

#[test]
fn approvals_are_off_unless_the_file_turns_them_on() {
    let absent = load(MINIMAL, &minimal_env()).unwrap();
    assert!(!absent.config.approvals.enabled);
    let empty = load(&format!("{MINIMAL}approvals: {{}}\n"), &minimal_env()).unwrap();
    assert!(!empty.config.approvals.enabled);
    let on = load(
        &format!("{MINIMAL}approvals: {{ enabled: true }}\n"),
        &minimal_env(),
    )
    .unwrap();
    assert!(on.config.approvals.enabled);
    let wrong = lines(load(
        &format!("{MINIMAL}approvals: {{ enable: true }}\n"),
        &minimal_env(),
    ));
    assert!(wrong.iter().any(|l| l.contains("approvals")), "{wrong:?}");
}
