//! Deleting a thread (ADR 0043): `deleteThread` erases the thread, its log, its files and its
//! links, keeps its forks, is refused while the thread works, and is the owner's alone.
//!
//! `cargo xtask dev e2e delete` needs the `app` profile and docker: it reads the artifact volume
//! with a throwaway container of the image of the `postgres` service (it has `ls`; the
//! orchestrator's own image is distroless) and the metrics through `docker compose exec edge wget`.
//! It deletes the threads it makes (and leaves the fork of the `coder-share` thread, a thread of the
//! user's list like any other scenario's).
//!
//! The agents: `chat` (`adam-agent` on the scripted `mock-persona`, whose `[mock:slow]` script keeps
//! a task `working` for twenty seconds) is the agent of the thread that works; `coder-share` (the
//! coder with no gate, on the model script `[mock:share]`) makes an SVG, a PNG and a JSON file and
//! shares them, so the orchestrator keeps three files under `threads/<thread>/` of its artifact
//! store. AG-UI starts a run, as the web does, and the resource API does the rest.
//!
//! The checks:
//! * active: a thread that works is refused with 409 `thread_active` and is untouched; cancelled, it
//!   is deleted and is a 404;
//! * another user's and the administrator's delete of the thread with files are 404 and change
//!   nothing;
//! * the owner's delete erases the thread, its files and its link; a second delete is 404;
//! * the fork survives, whole, with its own copy of the files; `threads_deleted_total` went up and
//!   nothing is left to purge;
//! * late reply: a model's title for a thread that is gone is dropped and counted, and the
//!   orchestrator is still ready and serves a new thread.
//!
//! Variables: `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `OTHER_EMAIL`
//! (someone-else@example.com), `ADMIN_EMAIL` (admin@example.com), `ORCH_SERVICE` (orchestrator),
//! `FILES_DIR` (dev/wiremock/coder-share/files), `CATALOG_FILE` and `CATALOG_LOCK`
//! (web/src/features/chat/lib/a2ui/catalog/), `TIMEOUT` (120), `RPC_TIMEOUT` (60). `docker compose`
//! runs in the current directory's project.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use anyhow::{Context, Result};

use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::{
    Env, Sheet, Stop, envelope, finished, head, jq, jqr, message_input, require_agents,
    require_tools, run_message, uuid, wait,
};

const EVERY: Duration = Duration::from_millis(500);
/// The names a stored file has in the directory store: its SHA-256.
const HASH_LENGTH: usize = 64;

struct Config {
    rpc: Rpc,
    /// The same person, as the client that signs its prompts.
    signing: Rpc,
    other: Rpc,
    admin: Rpc,
    base: String,
    root: PathBuf,
    email: String,
    service: String,
    files_dir: PathBuf,
    catalog_file: PathBuf,
    catalog_lock: PathBuf,
    timeout: u64,
}

impl Config {
    fn of(env: &Env, root: &Path) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let email = env.or("AUTH_EMAIL", "dev@example.com");
        let auth = auth_header(env, &email)?;
        let signing = auth_header(&env.with("OIDC_AZP", "dev-signing"), &email)?;
        let other = auth_header(env, &env.or("OTHER_EMAIL", "someone-else@example.com"))?;
        let admin = auth_header(env, &env.or("ADMIN_EMAIL", "admin@example.com"))?;
        let path = |name: &str, default: &str| {
            env.get(name)
                .map_or_else(|| root.join(default), PathBuf::from)
        };
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            signing: Rpc::new(env, &base, signing)?,
            other: Rpc::new(env, &base, other)?,
            admin: Rpc::new(env, &base, admin)?,
            base,
            root: root.to_path_buf(),
            email,
            service: env.or("ORCH_SERVICE", "orchestrator"),
            files_dir: path("FILES_DIR", "dev/wiremock/coder-share/files"),
            catalog_file: path(
                "CATALOG_FILE",
                "web/src/features/chat/lib/a2ui/catalog/catalog.json",
            ),
            catalog_lock: path(
                "CATALOG_LOCK",
                "web/src/features/chat/lib/a2ui/catalog/catalog.lock.json",
            ),
            timeout: env.seconds("TIMEOUT", 120)?,
        })
    }

    /// The state the API says, or nothing.
    fn state_of(&self, thread: &str) -> Result<String> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        jqr(".state // empty", &reply.body)
    }

    /// Whether the resource API says `state` within `TIMEOUT` seconds.
    fn reaches(&self, thread: &str, state: &str) -> Result<bool> {
        wait::for_state(
            &self.rpc,
            thread,
            state,
            EVERY,
            self.timeout.saturating_mul(2),
            Duration::from_secs(self.timeout),
        )
    }

    /// A check that the thread reaches `state`; its FAIL line says the state it is in.
    fn check_reaches(
        &self,
        sheet: &mut Sheet,
        thread: &str,
        state: &str,
        ok: &str,
        bad: &str,
    ) -> Result<()> {
        if self.reaches(thread, state)? {
            sheet.ok(ok);
        } else {
            sheet.bad(&format!("{bad} (it is '{}')", self.state_of(thread)?));
        }
        Ok(())
    }

    /// The call of a procedure on a thread, as `rpc` sends it.
    fn on(rpc: &Rpc, procedure: &str, thread: &str) -> Result<Reply> {
        rpc.call(procedure, &[Arg::Text("threadId", thread)])
    }

    /// One run (one message) on a new thread, to its end; its status.
    fn say(&self, agent: &str, thread: &str, text: &str) -> Result<String> {
        Ok(run_message(&self.rpc, agent, thread, text, "{}", self.timeout)?.0)
    }

    /// The body of a metric's sample, read from inside the stack; `none` when it has none.
    fn metric(&self, name: &str) -> Result<String> {
        let out = Command::new("docker")
            .args(["compose", "exec", "-T", "edge", "wget", "-qO-"])
            .arg(format!("http://{}:8080/metrics", self.service))
            .stderr(Stdio::null())
            .output()
            .context("run docker")?;
        Ok(samples(&String::from_utf8_lossy(&out.stdout), name))
    }
}

/// What `awk '$1 == name { print $2 } END { if (!found) print "none" }'` printed of `metrics`.
fn samples(metrics: &str, name: &str) -> String {
    let found: Vec<&str> = metrics
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.next() == Some(name)).then(|| fields.next().unwrap_or_default())
        })
        .collect();
    if found.is_empty() {
        "none".into()
    } else {
        found.join("\n")
    }
}

/// Whether `after` is at least one more than `before`, both whole numbers.
fn went_up(before: &str, after: &str) -> bool {
    match (before.parse::<i64>(), after.parse::<i64>()) {
        (Ok(before), Ok(after)) => after >= before.saturating_add(1),
        _ => false,
    }
}

/// The output of `docker <args>`, without its trailing newlines; empty when it failed.
fn docker(args: &[&str]) -> Result<String> {
    let out = Command::new("docker")
        .args(args)
        .stderr(Stdio::null())
        .output()
        .context("run docker")?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .trim_end_matches('\n')
        .to_string())
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

/// The artifact volume, read by a throwaway container.
struct Volume {
    name: String,
    image: String,
}

impl Volume {
    /// The volume of the compose service `ORCH_SERVICE` and the image of `postgres`.
    fn of(config: &Config) -> Result<Self> {
        let ids = |service: &str| docker(&["compose", "ps", "-q", service]);
        let container = first_line(&ids(&config.service)?).to_string();
        let mut name = String::new();
        if !container.is_empty() {
            let mounts = r#"{{range .Mounts}}{{if eq .Destination "/var/lib/orchestrator/artifacts"}}{{.Name}}{{end}}{{end}}"#;
            name = docker(&["inspect", "--format", mounts, &container])?;
        }
        let postgres = first_line(&ids("postgres")?).to_string();
        let image = docker(&["inspect", "--format", "{{.Config.Image}}", &postgres])?;
        if name.is_empty() || image.is_empty() {
            eprintln!(
                "cannot find the artifact volume of the compose service '{}' (ORCH_SERVICE) or an image to read it with: is the stack started with docker compose from this repository?",
                config.service
            );
            return Err(Stop(2).into());
        }
        Ok(Self { name, image })
    }

    /// The names under `dir` of the artifact root; none when it is not there.
    fn ls(&self, dir: &str) -> Result<Vec<String>> {
        let mount = format!("{}:/a:ro", self.name);
        let path = format!("/a/{dir}");
        let names = docker(&[
            "run",
            "--rm",
            "-v",
            &mount,
            "--entrypoint",
            "ls",
            &self.image,
            &path,
        ])?;
        Ok(names.lines().map(String::from).collect())
    }

    /// How many of the names are a file's hash.
    fn files(&self, dir: &str) -> Result<usize> {
        Ok(self.ls(dir)?.iter().filter(|n| is_hash(n)).count())
    }
}

fn is_hash(name: &str) -> bool {
    name.len() == HASH_LENGTH && name.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// The SHA-256 of `bytes` as `sha256sum` (else `shasum -a 256`) prints it.
fn sha256(bytes: &[u8]) -> Result<String> {
    let mut command = if crate::util::which("sha256sum").is_some() {
        Command::new("sha256sum")
    } else {
        let mut command = Command::new("shasum");
        command.args(["-a", "256"]);
        command
    };
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("run sha256sum")?;
    child
        .stdin
        .take()
        .context("no stdin of sha256sum")?
        .write_all(bytes)?;
    let out = child.wait_with_output().context("wait for sha256sum")?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string())
}

fn count(program: &str, thread: &str, input: &str) -> Result<String> {
    Ok(jq(&["-r", "--arg", "id", thread, program], input)?.1)
}

const LISTED: &str = "[.[] | select(.id == $id)] | length";

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "delete e2e")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let config = Config::of(env, root)?;
    require_tools(&["curl", "jq", "docker"])?;
    the_files(&config, sheet)?;
    let volume = the_stack(&config)?;

    // Dropped, and so stopped, however the scenario ends.
    let mut background = None;
    a_working_thread(&config, sheet, &mut background)?;
    let shared = a_shared_thread(&config, sheet, &volume)?;
    somebody_else(&config, sheet, &volume, &shared)?;
    let before = the_owner(&config, sheet, &volume, &shared)?;
    the_fork(&config, sheet, &volume, &shared, &before)?;
    a_late_reply(&config, sheet)?;
    if let Some(slow) = background {
        slow.wait()?;
    }
    Ok(())
}

fn the_files(config: &Config, sheet: &mut Sheet) -> Result<()> {
    let files = ["chart.svg", "square.png", "report.json"].map(|f| config.files_dir.join(f));
    for file in [&config.catalog_file, &config.catalog_lock]
        .into_iter()
        .chain(&files)
    {
        if !file.is_file() {
            sheet.bad(&format!(
                "{} does not exist (CATALOG_FILE, CATALOG_LOCK and FILES_DIR name the catalog, its lock and the files)",
                file.display()
            ));
            return Err(Stop(1).into());
        }
    }
    Ok(())
}

/// What the stack must offer, and its artifact volume.
fn the_stack(config: &Config) -> Result<Volume> {
    require_agents(&config.rpc, &["chat", "coder-share"])?;
    let me =
        |program: &str| -> Result<String> { jqr(program, &config.rpc.call("getMe", &[])?.body) };
    if me(r#"[.permissions[].permission] | index("thread.delete") != null"#)? != "true" {
        eprintln!(
            "getMe does not list thread.delete for {}: is dev/orchestrator.yaml the one of ADR 0043 (the roles list it)?",
            config.email
        );
        return Err(Stop(2).into());
    }
    if me(r#".sharing // "disabled""#)? == "disabled" {
        eprintln!(
            "sharing is disabled for {} (getMe): dev/orchestrator.yaml has a `sharing` section and the roles hold thread.share",
            config.email
        );
        return Err(Stop(2).into());
    }
    Volume::of(config)
}

fn a_working_thread(
    config: &Config,
    sheet: &mut Sheet,
    background: &mut Option<super::rpc::Pending>,
) -> Result<()> {
    sheet.say("== a thread that works is refused, and goes when it has ended");
    let slow = uuid()?;
    let input = message_input(
        &slow,
        "[mock:slow] Refactor the parser, and take your time.",
        "{}",
    )?;
    *background = Some(config.rpc.start_frames(
        "runAgent",
        &[Arg::Text("agentId", "chat"), Arg::Json("body", &input)],
        config.timeout,
    )?);
    config.check_reaches(
        sheet,
        &slow,
        "working",
        "the thread works (the agent said so, and the task takes twenty seconds)",
        "the thread never reached working",
    )?;
    let refused = Config::on(&config.rpc, "deleteThread", &slow)?;
    sheet.expect(
        "DELETE of a thread that works is 409",
        &refused.status,
        "409",
    );
    sheet.expect(
        "it says thread_active, a code the web acts on",
        &error_code(&refused.body)?,
        "thread_active",
    );
    sheet.expect(
        "the thread is untouched: it still works",
        &config.state_of(&slow)?,
        "working",
    );
    let listed = config
        .rpc
        .call("listThreads", &[Arg::Json("limit", "100")])?;
    sheet.expect(
        "and is still listed",
        &count(LISTED, &slow, &listed.body)?,
        "1",
    );
    // A success is 200 whatever the route answered: cancelThread was 202, deleteThread 204,
    // forkThread 201.
    sheet.expect(
        "stopping it is accepted (200; 202 on the route)",
        &Config::on(&config.rpc, "cancelThread", &slow)?.status,
        "200",
    );
    config.check_reaches(
        sheet,
        &slow,
        "cancelled",
        "the thread is cancelled when the agent reports the stop",
        "the thread did not reach cancelled",
    )?;
    sheet.expect(
        "DELETE of the cancelled thread is 200 (204 on the route)",
        &Config::on(&config.rpc, "deleteThread", &slow)?.status,
        "200",
    );
    sheet.expect(
        "the thread is a 404 now",
        &Config::on(&config.rpc, "getThread", &slow)?.status,
        "404",
    );
    Ok(())
}

/// The thread with files, its fork and its link.
struct Shared {
    thread: String,
    fork: String,
    fork_cut: String,
    token: String,
    first_sha: String,
}

/// The RunAgentInput of a first message with the screen's catalog.
fn catalog_input(config: &Config, thread: &str, text: &str) -> Result<String> {
    let lock = std::fs::read_to_string(&config.catalog_lock)
        .with_context(|| format!("read {}", config.catalog_lock.display()))?;
    let version = jqr(".version", &lock)?;
    let digest = jqr(".digest", &lock)?;
    let catalog = std::fs::read_to_string(&config.catalog_file)
        .with_context(|| format!("read {}", config.catalog_file.display()))?;
    let (run, message) = (uuid()?, uuid()?);
    let (ok, input) = jq(
        &[
            "-c",
            "--arg",
            "thread",
            thread,
            "--arg",
            "run",
            &run,
            "--arg",
            "msg",
            &message,
            "--arg",
            "text",
            text,
            "--argjson",
            "version",
            &version,
            "--arg",
            "digest",
            &digest,
            r#"{
        threadId: $thread, runId: $run, state: {}, tools: [], context: [],
        messages: [{id: $msg, role: "user", content: $text}],
        forwardedProps: {"vymalo.uiCatalog": {catalogId: .catalogId, version: $version, digest: $digest, catalog: .}}}"#,
        ],
        &catalog,
    )?;
    if !ok {
        return Err(Stop(2).into());
    }
    Ok(input)
}

fn a_shared_thread(config: &Config, sheet: &mut Sheet, volume: &Volume) -> Result<Shared> {
    sheet.say("== a thread with three files, a fork and a link");
    let thread = uuid()?;
    let input = catalog_input(
        config,
        &thread,
        "[mock:share] make me a small chart as an SVG, a picture and a report, and show them to me",
    )?;
    let reply = config.rpc.frames(
        "runAgent",
        &[
            Arg::Text("agentId", "coder-share"),
            Arg::Json("body", &input),
        ],
        Some(config.timeout),
    )?;
    sheet.expect(
        "the run is accepted",
        &super::rpc::frames_code(&reply),
        "200",
    );
    config.check_reaches(
        sheet,
        &thread,
        "done",
        "the thread ends done",
        "the thread did not end done",
    )?;
    let export = config.rpc.export_or(&thread, r#"{"events":[]}"#)?;
    sheet.expect(
        "the log's ui_catalog is a ui-catalog/v2 document (protocolVersion \"1.0\")",
        &jqr(
            r#"[.events[] | select(.kind == "ui_catalog") | .data.catalog.protocolVersion] | first // empty"#,
            &export,
        )?,
        "1.0",
    );
    let shas = jqr(
        r#"[.events[] | select(.kind == "artifact" and .data.file != null) | .data.file.sha256] | unique | .[]"#,
        &export,
    )?;
    let files = shas.lines().filter(|l| !l.is_empty()).count();
    sheet.expect("the log has three files", &files.to_string(), "3");
    let first_sha = first_line(&shas).to_string();
    sheet.expect(
        "the volume holds the three files of the thread (and a meta file beside each of the directory store's)",
        &volume.files(&format!("threads/{thread}"))?.to_string(),
        "3",
    );
    let fork = uuid()?;
    // The cut is the end of the turn that holds `after`, and the screen's catalog is the log's first
    // event, so `after: 1` would end the turn before the person's message and copy no file: cut at
    // the last event of the log, where the three files are.
    let last_seq = jqr("[.events[].seq] | max // 0", &export)?;
    let body = jq(
        &[
            "-n",
            "--arg",
            "id",
            &fork,
            "--argjson",
            "after",
            &last_seq,
            "{after: $after, id: $id}",
        ],
        "",
    )?
    .1;
    let forked = config.rpc.call(
        "forkThread",
        &[Arg::Text("threadId", &thread), Arg::Json("body", &body)],
    )?;
    sheet.expect(
        "forking the thread is 200 (201 on the route)",
        &forked.status,
        "200",
    );
    let fork_cut = jqr(".forkedFrom.seq", &forked.body)?;
    sheet.expect(
        "the fork copied the files into its own directory",
        &volume.files(&format!("threads/{fork}"))?.to_string(),
        "3",
    );
    let view = Config::on(&config.rpc, "getThread", &fork)?;
    sheet.expect(
        "the fork is nested under its parent",
        &jq(
            &["-r", "--arg", "p", &thread, ".nestedUnder == $p"],
            &view.body,
        )?
        .1,
        "true",
    );
    let shared = config.rpc.call(
        "shareThread",
        &[
            Arg::Text("threadId", &thread),
            Arg::Json("body", r#"{"visibility":"internal"}"#),
        ],
    )?;
    sheet.expect("sharing the thread is 200", &shared.status, "200");
    let token = jqr(r#".url // empty | sub("^.*/s/"; "")"#, &shared.body)?;
    if token.is_empty() {
        sheet.bad(&format!(
            "the share has no link: {}",
            head(&shared.body, 300)
        ));
    } else {
        sheet.ok("the link has a token");
    }
    sheet.expect(
        "another user opens the link: 200",
        &open_link(&config.other, &token)?,
        "200",
    );
    Ok(Shared {
        thread,
        fork,
        fork_cut,
        token,
        first_sha,
    })
}

fn open_link(rpc: &Rpc, token: &str) -> Result<String> {
    rpc.status("getSharedThread", &[Arg::Text("token", token)])
}

fn somebody_else(config: &Config, sheet: &mut Sheet, volume: &Volume, s: &Shared) -> Result<()> {
    sheet.say("== somebody else's delete is a 404 and changes nothing");
    sheet.expect(
        "another user's DELETE is 404",
        &Config::on(&config.other, "deleteThread", &s.thread)?.status,
        "404",
    );
    sheet.expect(
        "the administrator's DELETE is 404",
        &Config::on(&config.admin, "deleteThread", &s.thread)?.status,
        "404",
    );
    sheet.expect(
        "the thread still reads",
        &Config::on(&config.rpc, "getThread", &s.thread)?.status,
        "200",
    );
    sheet.expect(
        "its link still opens",
        &open_link(&config.other, &s.token)?,
        "200",
    );
    sheet.expect(
        "its files are still in the volume",
        &volume.files(&format!("threads/{}", s.thread))?.to_string(),
        "3",
    );
    Ok(())
}

/// `rpc_file` of `readArtifact`.
fn artifact(config: &Config, thread: &str, sha: &str) -> Result<super::rpc::File> {
    config.rpc.file(
        "readArtifact",
        &[Arg::Text("threadId", thread), Arg::Text("sha256", sha)],
    )
}

/// The owner's delete; the count of deleted threads before it.
fn the_owner(config: &Config, sheet: &mut Sheet, volume: &Volume, s: &Shared) -> Result<String> {
    sheet.say("== the owner deletes it");
    let before = config.metric("threads_deleted_total")?;
    let deleted = Config::on(&config.rpc, "deleteThread", &s.thread)?;
    sheet.expect("DELETE is 200 (204 on the route)", &deleted.status, "200");
    // A 204 had no body; a procedure with none answers `{}`.
    sheet.expect("no body", &jq(&["-c", "."], &deleted.body)?.1, "{}");
    sheet.expect(
        "the thread is a 404",
        &Config::on(&config.rpc, "getThread", &s.thread)?.status,
        "404",
    );
    sheet.expect(
        "and so is its export",
        &config
            .rpc
            .file("exportThread", &[Arg::Text("threadId", &s.thread)])?
            .code,
        "404",
    );
    sheet.expect(
        "the link is a 404 for the user it was shown to",
        &open_link(&config.other, &s.token)?,
        "404",
    );
    sheet.expect(
        "and for the owner",
        &open_link(&config.rpc, &s.token)?,
        "404",
    );
    sheet.expect(
        "the thread's directory is gone from the volume",
        &volume
            .ls(&format!("threads/{}", s.thread))?
            .len()
            .to_string(),
        "0",
    );
    sheet.expect(
        "and its file is a 404 through the API",
        &artifact(config, &s.thread, &s.first_sha)?.code,
        "404",
    );
    sheet.expect(
        "a second DELETE is 404",
        &Config::on(&config.rpc, "deleteThread", &s.thread)?.status,
        "404",
    );
    Ok(before)
}

fn the_fork(
    config: &Config,
    sheet: &mut Sheet,
    volume: &Volume,
    s: &Shared,
    before: &str,
) -> Result<()> {
    sheet.say("== the fork survives, whole");
    let view = Config::on(&config.rpc, "getThread", &s.fork)?;
    sheet.expect("the fork reads (200)", &view.status, "200");
    sheet.expect(
        "it says it was forked from a thread that is gone (no threadId; the kind and the cut stay)",
        &jq(
            &[
                "-r",
                "--arg",
                "seq",
                &s.fork_cut,
                r#"[(.forkedFrom.threadId == null), .forkedFrom.kind, (.forkedFrom.seq == ($seq | tonumber))] | join(" ")"#,
            ],
            &view.body,
        )?
        .1,
        "true fork true",
    );
    sheet.expect(
        "it is on the list's own level now",
        &jqr("(.nestedUnder != null)", &view.body)?,
        "false",
    );
    let listed = config.rpc.call(
        "listThreads",
        &[Arg::Json("limit", "100"), Arg::Text("order", "rail")],
    )?;
    sheet.expect(
        "and in the list",
        &count(LISTED, &s.fork, &listed.body)?,
        "1",
    );
    let export = config.rpc.export(&s.fork)?.body;
    sheet.expect(
        "it has every event it copied",
        &jqr(
            r#"[.events[] | select(.kind == "artifact")] | length"#,
            &export,
        )?,
        "3",
    );
    let own = artifact(config, &s.fork, &s.first_sha)?;
    sheet.expect("its own copy of the file is served (200)", &own.code, "200");
    sheet.expect(
        "and is the file (the hash is the key)",
        &sha256(&own.bytes)?,
        &s.first_sha,
    );
    sheet.expect(
        "the fork's files are still in the volume",
        &volume.files(&format!("threads/{}", s.fork))?.to_string(),
        "3",
    );
    let after = config.metric("threads_deleted_total")?;
    sheet.check(
        went_up(before, &after),
        &format!("threads_deleted_total went up ({before} to {after})"),
        &format!("threads_deleted_total did not go up (was '{before}', is '{after}')"),
    );
    sheet.expect(
        "nothing is left to purge (thread_purges_pending)",
        &config.metric("thread_purges_pending")?,
        "0",
    );
    Ok(())
}

fn a_late_reply(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== a model's late reply for a deleted thread is dropped");
    let late = uuid()?;
    let dropped = r#"late_input_dropped_total{source="dispatcher"}"#;
    let before = config.metric(dropped)?;
    // The title is the orchestrator's own model call, made with the person's signed prompt and never
    // without one (ADR 0123): this run is sent as the signing client, with the envelope of its
    // message.
    let text = "[mock:title-slow] hello there";
    let message = uuid()?;
    let input = jq(
        &[
            "-nc",
            "--arg",
            "thread",
            &late,
            "--arg",
            "run",
            &uuid()?,
            "--arg",
            "msg",
            &message,
            "--arg",
            "text",
            text,
            r#"{
  threadId: $thread, runId: $run, state: {}, tools: [], context: [],
  messages: [{id: $msg, role: "user", content: $text}], forwardedProps: {}}"#,
        ],
        "",
    )?
    .1;
    let envelope = envelope::of(&config.root, "chat", &late, &message, text)?;
    let reply = config.signing.frames(
        "runAgent",
        &[
            Arg::Text("agentId", "chat"),
            Arg::Json("body", &input),
            Arg::Text("promptUserSignature", &envelope),
        ],
        Some(config.timeout),
    )?;
    sheet.expect(
        "the run is accepted",
        &super::rpc::frames_code(&reply),
        "200",
    );
    let done = config.reaches(&late, "done")?;
    sheet.check(
        done,
        "the thread ends done (its title is on its way: the model takes six seconds)",
        "the thread did not end done",
    );
    // The title is asked for right after the first reply: delete now, while the model is thinking.
    sheet.expect(
        "DELETE is 200 (204 on the route)",
        &Config::on(&config.rpc, "deleteThread", &late)?.status,
        "200",
    );
    std::thread::sleep(Duration::from_secs(10));
    let after = config.metric(dropped)?;
    sheet.check(
        went_up(&before, &after),
        &format!(
            "the late title was dropped and counted (late_input_dropped_total {before} to {after})"
        ),
        &format!(
            "the late title was not counted (late_input_dropped_total was '{before}', is '{after}')"
        ),
    );
    sheet.expect("the orchestrator is ready", &ready(&config.base)?, "200");
    let again = uuid()?;
    sheet.expect(
        "a new thread is accepted",
        &config.say("chat", &again, "hello again")?,
        "200",
    );
    config.check_reaches(
        sheet,
        &again,
        "done",
        "and served to its end",
        "the new thread did not end done",
    )?;
    sheet.expect(
        "the deleted thread is still a 404",
        &Config::on(&config.rpc, "getThread", &late)?.status,
        "404",
    );
    Ok(())
}

/// The status of `<base>/readyz`; `000` when nothing answered.
fn ready(base: &str) -> Result<String> {
    let out = Command::new("curl")
        .args(["-sS", "-o", "/dev/null", "-w", "%{http_code}"])
        .args(["--max-time", "30"])
        .arg(format!("{base}/readyz"))
        .stderr(Stdio::null())
        .output()
        .context("run curl")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn config(base: &str) -> Result<Config> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ]);
        Config::of(&env, &root())
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, "{}".into()))?;
        let mut sheet = Sheet::new();
        a_working_thread(&config(&base)?, &mut sheet, &mut None)?;
        assert_eq!(super::super::code(Ok(()), &sheet)?, 1);
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        let mut sheet = Sheet::new();
        // The run left in the background is stopped with its handle, not waited for.
        a_working_thread(&config(&silent()?)?, &mut sheet, &mut None)?;
        assert!(sheet.failed);
        assert!(started.elapsed().as_secs() < 25, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn a_missing_file_stops_before_any_call() -> Result<()> {
        let mut config = config("http://127.0.0.1:1")?;
        config.files_dir = PathBuf::from("/nonexistent");
        let mut sheet = Sheet::new();
        let stopped = the_files(&config, &mut sheet);
        assert_eq!(super::super::code(stopped, &sheet)?, 1);
        assert_eq!(sheet.lines.len(), 1);
        Ok(())
    }

    #[test]
    fn a_metric_is_read_by_its_whole_name() {
        let metrics = "a_total 1\nb{source=\"x\"} 2\n";
        assert_eq!(samples(metrics, "a_total"), "1");
        assert_eq!(samples(metrics, r#"b{source="x"}"#), "2");
        assert_eq!(samples(metrics, "b"), "none");
        assert!(went_up("1", "2"));
        assert!(!went_up("2", "2"));
        assert!(!went_up("none", "2"));
    }

    #[test]
    fn only_a_hash_is_a_file() {
        assert!(is_hash(&"a1".repeat(32)));
        assert!(!is_hash(&format!("{}.meta", "a".repeat(64))));
        assert!(!is_hash("meta"));
    }
}
