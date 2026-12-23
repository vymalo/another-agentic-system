//! The coder's workspaces (MVP slice 7): a task that names no repository, a repository the coder
//! creates when the person says yes, and a second repository that joins a workspace only when the
//! person says yes. The person answers each question as the web does: the coder asks it as ONE question
//! set (`questions/v1`, a single-choice question `consent`, options `yes` and `no`), the run ends on an
//! interrupt that carries the set, and one resume answers it, as `dev e2e questions` does for its three
//! questions. Nothing here talks to the coder: the chain goes through the orchestrator and the edge, and
//! the git, GitHub and CI sides are the stack's mocks.
//!
//! `cargo xtask dev e2e workspace` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`; the coder image is about 2.9 GB, linux/amd64 only). `SCENARIOS="second-repo"` runs only
//! those named, and `GITHUB_AUTH=app` is for a stack that runs the coder as a GitHub App
//! (dev/compose.github-app.yaml).
//!
//! Each scenario is one new thread on the coder, `adam`. Its model is `mock-coder`: a task that carries
//! `[mock:create-repo]` or `[mock:second-repo]` selects the script
//! (dev/coder/wiremock/mock-openai/mappings/coder-script.json, vendored from adam-rs). The catalog sent
//! with the first message is the one the web ships (catalog.json and catalog.lock.json: a
//! `ui-catalog/v2` document, its `protocolVersion` "1.0"); the thread holds it afterwards.
//!
//! * create-repo (yes): "Write a fib.sh ... I'll give you a repo later." The coder builds the project in
//!   a scratch project and stops with a question: the thread is `blocked`, and nothing was pushed, opened
//!   or created. The person then asks for `scratch/fib-<id>` in words; the coder calls
//!   `create_repository`, whose question the TOOL writes: one set, whose intro says the repository will
//!   be private and empty, and still nothing was created. One resume answers `consent = yes`, and then:
//!   - the run ends RUN_FINISHED (success) and the thread `done`, and the log has the answer;
//!   - exactly one POST /orgs/scratch/repos reached mock-github, AFTER the answer, for that name,
//!     private, empty;
//!   - `main` is the one empty commit, the agent's branch is on git-server at the commit the `branch`
//!     artifact names, and fib.sh on it prints the first seven Fibonacci numbers;
//!   - the last `checks` artifact passed on the pushed commit, and the job runs under the gate
//!     `ci+agent_checks`: an `agent_checks` card passed on that commit, and one `vymalo.ci` card,
//!     `mock-ci/build`, `success`, for it and for the new repository;
//!   - exactly one pull request, head = the branch, base = main;
//!   - every call to mock-github's /repos/... and /orgs/... carried the coder's credential, and the
//!     credential is nowhere in the thread's export.
//! * create-repo-no is the same up to the question: the thread stays `blocked`, mock-github never saw a
//!   creation, git-server never heard of the repository and no pull request exists.
//! * second-repo (yes): the task names local/sandbox and asks for the shared greeting, which lives in
//!   local/library (seeded, never named): the coder calls `request_repository`, so the thread is
//!   `blocked` on a set whose intro names the repository and quotes the reason, no pull request exists,
//!   and git-server has not been asked for local/library (only its access log tells). After `yes` the
//!   thread ends `done`, hello.txt holds the library's greeting, git-server was asked for local/library
//!   AFTER the answer, and the gate, the checks and the one pull request hold as above.
//! * second-repo-no: git-server was NEVER asked for local/library, no pull request was opened, and the
//!   thread is `blocked` again.
//!
//! A consent question that comes as text is a FAIL and a NOTE, and is answered with the text `yes` or
//! `no`; the coder counts no words as a consent, so what follows fails too.
//!
//! Needs curl, jq and git. Variables (defaults match compose.yaml on one machine): `BASE_URL`,
//! `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com), `MOCK_GITHUB_URL`, `MOCK_GITHUB_PORT` (8092; its
//! journal is emptied at the start of each scenario), `GIT_SERVER_URL`, `GIT_SERVER_PORT` (8093, from the
//! host), `REPO_BASE_URL` (http://git-server:8080, where the coder finds git-server), `CATALOG_FILE` and
//! `CATALOG_LOCK` (the screen's catalog and its {version, digest}), `TIMEOUT` (300, the seconds to wait
//! for a run to end), `SCENARIOS` (create-repo create-repo-no second-repo second-repo-no), `GITHUB_AUTH`
//! (`token` or `app`), `MOCK_GITHUB_TOKEN` (dev-github-token), `GIT_SERVER_LOGS` (a command that prints
//! git-server's access log, for a machine without docker; without either, those checks are skipped),
//! `RPC_TIMEOUT` (60).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use super::docker::Docker;
use super::questions::{or_none, why};
use super::rpc::{Arg, Rpc, frames_code};
use super::scene::{
    curl, events, give_up, holds, made, mock, outcome, person, show, stop, verdict,
};
use super::{
    Env, Sheet, Stop, head, jq, jq_or, jqr, require_tools, reset_journal, uuid, wait_stopped,
};
use crate::util::{TempDir, root};

const CATALOG: &str = "web/src/features/chat/lib/a2ui/catalog";
const ALL: [&str; 4] = [
    "create-repo",
    "create-repo-no",
    "second-repo",
    "second-repo-no",
];
/// The tree of a commit with no file.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const CREATIONS: &str = "/orgs/scratch/repos";
const ANY_CREATION: &str = "/orgs/.*/repos";
const ANY_PULL: &str = "/repos/.*/pulls";
const MINTS: &str = "/app/installations/67890/access_tokens";

/// The words the coder spoke in a run. A live delta continues from its offset (UTF-16 code units; the
/// mock's words are ASCII, so jq's string positions), any other delta is appended.
const SAID: &str = r#"reduce .[] as $f ({order: [], text: {}};
      if $f.type == "TEXT_MESSAGE_START" and $f.role == "assistant" then
        (if (.text | has($f.messageId)) then . else (.order += [$f.messageId] | .text[$f.messageId] = "") end)
      elif $f.type == "TEXT_MESSAGE_CONTENT" and (.text | has($f.messageId)) then
        .text[$f.messageId] |= ((if $f.metadata["vymalo.live"].offset != null then .[0:$f.metadata["vymalo.live"].offset] else . end) + $f.delta)
      else . end)
    | [.order[] as $id | .text[$id]] | join(" ")"#;
/// An App given its owners (GITHUB_APP_OWNERS) first finds the owner's installation with its JWT.
const LOOKUP: &str =
    r#".url | split("?")[0] | test("^/(orgs/[^/]+|repos/[^/]+/[^/]+)/installation$")"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, vec!["docker".into()])
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: Vec<String>) -> Result<i32> {
    let body = body(env, sheet, docker);
    verdict(sheet, body, "workspace e2e")
}

/// One run of the thread, once it has ended and the thread has settled.
#[derive(Default)]
struct Run {
    /// `success`, `interrupt`, `error: <code>`, or empty.
    outcome: String,
    /// The state the thread ended in.
    state: String,
    /// The coder's words, its messages joined with a space.
    said: String,
    /// The run's own frames.
    frames: String,
    /// Every event of the thread so far.
    events: String,
}

impl Run {
    fn asks(&self) -> bool {
        self.outcome == "interrupt" && self.state == "blocked"
    }
}

/// The question a run ended on; the ids are empty when it carried no set.
struct Asked {
    interrupt: String,
    ask: String,
    /// The lead and the reason the coder's consent tools write there.
    intro: String,
}

/// What a job published.
struct Published {
    /// The tree the checks ran on.
    checks_tree: String,
    /// The branch, cloned.
    clone: Option<PathBuf>,
}

struct Scene<'a> {
    sheet: &'a mut Sheet,
    rpc: Rpc,
    docker: Docker,
    dir: TempDir,
    /// `token` or `app`.
    app: bool,
    token: String,
    github: String,
    git_server: String,
    repo_base: String,
    /// A command that prints git-server's log.
    git_server_logs: Option<String>,
    /// `forwardedProps` of a first message.
    props: String,
    timeout: u64,
    thread: String,
    label: String,
}

fn body(env: &Env, sheet: &mut Sheet, docker: Vec<String>) -> Result<()> {
    require_tools(&["curl", "jq", "git"])?;
    let auth = env.or("GITHUB_AUTH", "token");
    if !["token", "app"].contains(&auth.as_str()) {
        return stop(
            2,
            &format!("GITHUB_AUTH must be token or app, not '{auth}'"),
        );
    }
    let scenarios = env.or("SCENARIOS", &ALL.join(" "));
    let scenarios: Vec<&str> = scenarios.split_whitespace().collect();
    if let Some(unknown) = scenarios.iter().find(|s| !ALL.contains(s)) {
        let all = ALL.join(" ");
        return stop(
            2,
            &format!("unknown scenario '{unknown}'; choose from: {all}"),
        );
    }
    let props = catalog_props(env, sheet)?;
    let rpc = person(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let mut scene = Scene {
        docker: Docker::of(docker),
        dir: TempDir::new("workspace")?,
        app: auth == "app",
        token: env
            .set("MOCK_GITHUB_TOKEN")
            .unwrap_or_else(|| "dev-github-token".into()),
        github: mock(env, "MOCK_GITHUB_URL", "MOCK_GITHUB_PORT", "8092"),
        git_server: mock(env, "GIT_SERVER_URL", "GIT_SERVER_PORT", "8093"),
        repo_base: env.url("REPO_BASE_URL", "http://git-server:8080"),
        git_server_logs: env.get("GIT_SERVER_LOGS"),
        props,
        timeout: env.seconds("TIMEOUT", 300)?,
        thread: String::new(),
        label: String::new(),
        rpc,
        sheet,
    };
    scene.the_coder_is_listed()?;
    for scenario in scenarios {
        scene.label = scenario.to_string();
        scene.thread = uuid()?;
        let answer = if scenario.ends_with("-no") {
            "no"
        } else {
            "yes"
        };
        if scenario.starts_with("create-repo") {
            scene.create_repo(answer)?;
        } else {
            scene.second_repo(answer)?;
        }
    }
    scene.sheet.say("");
    Ok(())
}

/// The `forwardedProps` that carry the screen's catalog.
fn catalog_props(env: &Env, sheet: &mut Sheet) -> Result<String> {
    let file = |variable: &str, name: &str| {
        env.get(variable)
            .map_or_else(|| root().join(CATALOG).join(name), PathBuf::from)
    };
    let catalog = file("CATALOG_FILE", "catalog.json");
    let lock = file("CATALOG_LOCK", "catalog.lock.json");
    for file in [&catalog, &lock] {
        if !file.is_file() {
            sheet.bad(&format!("{} does not exist (CATALOG_FILE and CATALOG_LOCK name the screen's catalog and its lock)", file.display()));
            return Err(Stop(1).into());
        }
    }
    let read = |file: &Path| {
        std::fs::read_to_string(file).with_context(|| format!("read {}", file.display()))
    };
    let (catalog, lock) = (read(&catalog)?, read(&lock)?);
    let protocol = jqr(r#".protocolVersion // "nothing""#, &catalog)?;
    if protocol != "1.0" {
        return give_up(
            sheet,
            &format!(
                "the screen's catalog says protocolVersion '{protocol}', want \"1.0\": a v0.9 catalog cannot be drawn by A2UI v1.0 (docs/api/ui-catalog-v2.md)"
            ),
        );
    }
    sheet.ok("the screen's catalog is a ui-catalog/v2 document (protocolVersion \"1.0\")");
    // The catalog is large, so it is read as input and not passed as an argument.
    let (_, props) = jq(
        &[
            "-cs",
            r#".[1] as $lock | .[0] | {"vymalo.uiCatalog": {catalogId, version: $lock.version, digest: $lock.digest, catalog: .}}"#,
        ],
        &format!("{catalog}\n{lock}"),
    )?;
    Ok(props)
}

/// `git <args>`: whether it left with 0, what it printed, and what it said.
fn git(args: &[&str]) -> Result<(bool, String, String)> {
    let out = Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .context("run git")?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_string();
    Ok((out.status.success(), text(&out.stdout), text(&out.stderr)))
}

/// How many: `None` for a count that could not be read.
fn number(count: &str) -> Option<u64> {
    count.parse().ok()
}

impl Scene<'_> {
    /// A check of the scenario that is running: its lines begin with its name.
    fn check(&mut self, passed: bool, name: &str, otherwise: &str) {
        let label = &self.label;
        self.sheet.check(
            passed,
            &format!("{label}: {name}"),
            &format!("{label}: {otherwise}"),
        );
    }

    fn skip(&mut self, what: &str) {
        self.sheet.say(format!("skip {}: {what}", self.label));
    }

    fn the_coder_is_listed(&mut self) -> Result<()> {
        let agents = self.rpc.call("listAgents", &[])?;
        if !agents.ok() {
            let said = format!("listAgents: {} {}", head(&agents.error, 300), agents.body);
            return give_up(self.sheet, &said);
        }
        if !holds(&agents.body, &[], r#"any(.[]; .id == "adam")"#)? {
            let ids = jq(&["-c", "[.[].id]"], &agents.body)?.1;
            return give_up(
                self.sheet,
                &format!("listAgents does not list coder (agents: {ids})"),
            );
        }
        self.sheet.ok("listAgents lists coder");
        Ok(())
    }

    // --- one run -------------------------------------------------------------------------------

    /// The RunAgentInput of one message.
    fn message(&self, text: &str, props: &str) -> Result<String> {
        super::message_input(&self.thread, text, props)
    }

    /// The RunAgentInput of the first one, which brings the screen's catalog.
    fn first_message(&self, text: &str) -> Result<String> {
        self.message(text, &self.props)
    }

    /// Posts the input, and waits for the run to end and the thread to settle. A stream that ends is
    /// not a run that ended (ADR 0082), so it is reopened from the last event seen.
    fn stream(&mut self, input: &str, run: &str) -> Result<Run> {
        let label = format!("{}, {run}", self.label);
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let args = [Arg::Text("agentId", "adam"), Arg::Json("body", input)];
        let reply = self.rpc.frames("runAgent", &args, Some(self.timeout))?;
        let code = frames_code(&reply);
        if code != "200" {
            self.sheet.bad(&format!(
                "{label}: runAgent adam answered HTTP {}: {} {}",
                or_none(&code, "none"),
                head(&reply.error, 300),
                head(&reply.body, 400)
            ));
            return Ok(Run {
                events: "[]".into(),
                ..Run::default()
            });
        }
        let frames = self
            .rpc
            .run_to_end(&self.thread, &reply.body, self.timeout)?;
        let every = Duration::from_secs(2);
        let run = Run {
            outcome: outcome(&frames)?,
            said: jqr(SAID, &events(&frames)?)?,
            state: wait_stopped(&self.rpc, &self.thread, every, deadline)?,
            events: self.rpc.log_of(&self.thread)?,
            frames,
        };
        let said = or_none(&run.said, "<nothing>");
        self.sheet.say(format!("{label}: the coder said: {said}"));
        Ok(run)
    }

    /// The run stopped to ask.
    fn stopped_to_ask(&mut self, run: &Run, what: &str, after: &str) -> Result<()> {
        let passed = run.asks();
        self.check(
            passed,
            &format!("{what}: the run ended RUN_FINISHED (interrupt), the thread is blocked"),
            &format!(
                "after {after} the run ended '{}' and the thread is '{}', want interrupt and blocked",
                or_none(&run.outcome, "none"),
                or_none(&run.state, "unknown")
            ),
        );
        if !passed {
            why(self.sheet, &run.events)?;
        }
        Ok(())
    }

    /// The thread waits on ONE question set of one single-choice question `consent`, options `yes` and
    /// `no`, the yes labelled `yes` (a substring).
    fn expect_consent(&mut self, run: &Run, yes: &str) -> Result<Asked> {
        let (_, interrupt) = jq(
            &[
                "-c",
                r#"[.[] | select(.type == "RUN_FINISHED")] | last | .outcome.interrupts[0] // {}"#,
            ],
            &events(&run.frames)?,
        )?;
        let (_, set) = jq(
            &["-c", r#".metadata["vymalo.questions"] // {}"#],
            &interrupt,
        )?;
        let mut asked = Asked {
            interrupt: jqr(".id // empty", &interrupt)?,
            ask: jqr(".askId // empty", &set)?,
            intro: jqr(".intro // empty", &set)?,
        };
        if asked.interrupt.is_empty() || asked.ask.is_empty() {
            let label = &self.label;
            self.sheet.bad(&format!("{label}: the consent question did not come as a question set: the interrupt is '{}'", head(&interrupt, 400)));
            self.sheet.say(format!("NOTE {label}: answering with text instead of the set (the coder counts no words as a consent: expect what follows to fail too)"));
            asked.interrupt.clear();
            return Ok(asked);
        }
        self.check(
            true,
            &format!("the thread waits on one question set (askId {})", asked.ask),
            "",
        );
        let one = holds(
            &set,
            &[],
            r#"(.questions | length) == 1 and .questions[0].id == "consent" and .questions[0].kind == "single"
        and ([.questions[0].options[].id] == ["yes", "no"])"#,
        )?;
        self.check(
            one,
            "the set asks one question, consent, and offers yes and no",
            &format!("the set is not one single-choice question 'consent' with the options yes and no: {}", head(&set, 500)),
        );
        let labelled = holds(
            &set,
            &[Arg::Text("l", yes)],
            ".questions[0].options[0].label | contains($l)",
        )?;
        let label = jqr(r#".questions[0].options[0].label // "none""#, &set)?;
        self.check(
            labelled,
            &format!("the yes option says '{yes}'"),
            &format!("the yes option is '{label}', want it to say '{yes}'"),
        );
        Ok(asked)
    }

    /// The person's answer to the set, as the web sends it, or as words when there was no set; then
    /// what the log holds for it.
    fn answer(&mut self, asked: &Asked, answer: &str, run: &str) -> Result<Run> {
        let input = if asked.interrupt.is_empty() {
            self.message(answer, "{}")?
        } else {
            made(
                &[
                    Arg::Text("thread", &self.thread),
                    Arg::Text("run", &uuid()?),
                    Arg::Text("int", &asked.interrupt),
                    Arg::Text("a", &asked.ask),
                    Arg::Text("v", answer),
                ],
                r#"{threadId: $thread, runId: $run, state: {}, tools: [], context: [], messages: [],
      resume: [{interruptId: $int, status: "resolved",
        payload: {askId: $a, answers: [{id: "consent", choices: [$v]}]}}]}"#,
            )?
        };
        self.stream(&input, run)
    }

    fn recorded(&mut self, asked: &Asked, answer: &str) -> Result<()> {
        if asked.interrupt.is_empty() {
            return Ok(());
        }
        let recorded = show(
            &self.rpc.export_or(&self.thread, "")?,
            &[Arg::Text("a", &asked.ask)],
            r#"[.events[] | select(.kind == "questions_answered" and .data.askId == $a)] | last
    | .data.answers.answers // [] | map("\(.id)=\(.choices // [] | join(","))") | join(" ")"#,
        )?;
        self.check(
            recorded == format!("consent={answer}"),
            &format!("the thread recorded the answer (questions_answered: consent={answer})"),
            &format!("the thread's questions_answered says '{recorded}', want consent={answer}"),
        );
        Ok(())
    }

    // --- the mocks -----------------------------------------------------------------------------

    fn reset_github(&mut self) -> Result<()> {
        let status = reset_journal(&self.github)?;
        self.check(
            status == "200",
            "mock-github's journal reset",
            &format!("mock-github's journal reset answered HTTP {status}"),
        );
        Ok(())
    }

    /// The requests of mock-github's journal that match.
    fn requests(&self, method: &str, path: &str) -> Result<String> {
        let request = made(
            &[Arg::Text("m", method), Arg::Text("p", path)],
            "{method: $m, urlPathPattern: $p}",
        )?;
        let url = format!("{}/__admin/requests/find", self.github);
        let json = "Content-Type: application/json";
        Ok(curl(&[
            "-s",
            "--max-time",
            "30",
            "-X",
            "POST",
            &url,
            "-H",
            json,
            "-d",
            &request,
        ])?
        .1)
    }

    /// How many such requests it saw since its journal was reset (`?` when it cannot be read).
    fn count(&self, method: &str, path: &str) -> Result<String> {
        jq_or(".requests | length", &self.requests(method, path)?, "?")
    }

    /// How often git-server's listing of the scratch owner has the repository; 0 when the owner has
    /// none yet (a 404).
    fn listed(&self, name: &str) -> Result<String> {
        let url = format!("{}/__repos/scratch/", self.git_server);
        let (_, said, _) = curl(&["-s", "-w", "\n%{http_code}", "--max-time", "30", &url])?;
        let (listing, status) = said.rsplit_once('\n').unwrap_or(("", &said));
        match status {
            "404" => Ok("0".into()),
            "200" => super::scene::show_or(
                listing,
                &[Arg::Text("n", &format!("{name}.git"))],
                "[.[]? | select(.name == $n)] | length",
                "?",
            ),
            _ => Ok("?".into()),
        }
    }

    /// git-server has not heard of the repository.
    fn not_listed(&mut self, name: &str, ok: &str, otherwise: &str) -> Result<()> {
        let listed = self.listed(name)?;
        self.check(listed == "0", ok, otherwise);
        Ok(())
    }

    /// How many lines of git-server's access log name the library repository, if it can be read. The
    /// repository is seeded, so only the log tells whether it was asked for; mock-ci does not watch it.
    fn library_requests(&self) -> Result<Option<u64>> {
        let out = if let Some(command) = &self.git_server_logs {
            Command::new("sh")
                .args(["-c", command])
                .stdin(Stdio::null())
                .output()
                .context("run GIT_SERVER_LOGS")?
        } else if self.docker.found() && self.docker.run(&["compose", "version"])?.status.success()
        {
            self.docker.app(&["logs", "--no-color", "git-server"])?
        } else {
            return Ok(None);
        };
        if !out.status.success() {
            return Ok(None);
        }
        let log = String::from_utf8_lossy(&out.stdout);
        let lines = log.lines().filter(|l| l.contains("/local/library.git"));
        Ok(Some(lines.count() as u64))
    }

    /// The tail of the logs that say why a CI report did not reach its job, when docker is here.
    fn dump_logs(&mut self) -> Result<()> {
        if !self.docker.found() {
            return Ok(());
        }
        for service in ["orchestrator", "mock-ci", "git-server"] {
            self.sheet
                .say(format!("     --- docker compose logs --tail 40 {service}"));
            let args = ["logs", "--no-color", "--tail", "40", service];
            let out = self.docker.app(&args)?;
            let log = String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned();
            for line in log.lines() {
                self.sheet.say(format!("     {line}"));
            }
        }
        Ok(())
    }

    /// mock-github's view of the coder's credential: every call to /repos/... and /orgs/... carried it
    /// (as an App, the lookups of an owner's installation carried the App's JWT instead).
    fn credentials(&mut self) -> Result<()> {
        let gets = self.requests("GET", "/(repos|orgs)/.*")?;
        let posts = self.requests("POST", "/(repos|orgs)/.*")?;
        let (ok, calls) = jq(
            &[
                "-cs",
                "[(.[0].requests + .[1].requests)[] | {url, authorization: (.headers | with_entries(.key |= ascii_downcase) | .authorization // \"\")}]",
            ],
            &format!("{gets}\n{posts}"),
        )?;
        let calls = if ok { calls } else { "[]".into() };
        let count = |program: &str, value: &str| {
            super::scene::show_or(
                &calls,
                &[Arg::Text("v", value)],
                &format!("[.[] | select({program})] | length"),
                "?",
            )
        };
        let some = |n: &str| number(n).is_some_and(|n| n >= 1);
        if !self.app {
            let want = format!("Bearer {}", self.token);
            let (n, wrong) = (count("true", "")?, count(".authorization != $v", &want)?);
            self.check(
                some(&n) && wrong == "0",
                &format!("all {n} call(s) to /repos/... and /orgs/... carried the token"),
                &format!(
                    "{wrong} of {n} call(s) to /repos/... and /orgs/... did not carry '{want}'"
                ),
            );
            return Ok(());
        }
        let jwt = r"^Bearer eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+$";
        let lookups = count(&format!("({LOOKUP})"), "")?;
        let not_jwt = count(
            &format!("({LOOKUP}) and (.authorization | test($v) | not)"),
            jwt,
        )?;
        let n = count(&format!("({LOOKUP}) | not"), "")?;
        let wrong = count(
            &format!("(({LOOKUP}) | not) and (.authorization | startswith($v) | not)"),
            "Bearer ghs_mockinstallationtoken",
        )?;
        let mints = self.count("POST", MINTS)?;
        self.check(
            some(&mints),
            &format!("the coder traded a JWT for an installation token ({mints} POST {MINTS})"),
            &format!("mock-github saw {mints} POST {MINTS}, want at least 1 (is the stack started with -f dev/compose.github-app.yaml?)"),
        );
        self.check(
            not_jwt == "0",
            &format!("the {lookups} installation lookup(s) carried the App's JWT"),
            &format!("{not_jwt} of {lookups} installation lookup(s) did not carry a JWT"),
        );
        self.check(
            some(&n) && wrong == "0",
            &format!("all {n} other call(s) to /repos/... and /orgs/... carried the installation token"),
            &format!("{wrong} of {n} other call(s) to /repos/... and /orgs/... did not carry 'Bearer ghs_mockinstallationtoken...'"),
        );
        Ok(())
    }

    /// The thread ended `done` after the coder's work reached `repo` on git-server: the artifacts, the
    /// gate, the CI card for that repository, the one pull request, the credential, and the branch.
    fn published(&mut self, run: &Run, repo: &str) -> Result<Published> {
        self.check(
            run.outcome == "success",
            "the run stream ended with RUN_FINISHED (success)",
            &format!(
                "the run stream ended with '{}', want RUN_FINISHED (success)",
                or_none(&run.outcome, "no terminal event")
            ),
        );
        let done = run.state == "done";
        self.check(
            done,
            "the thread ended done",
            &format!(
                "the thread ended '{}' (after at most {}s), want done",
                or_none(&run.state, "unknown"),
                self.timeout
            ),
        );
        if !done {
            why(self.sheet, &run.events)?;
            self.dump_logs()?;
        }
        // An artifact reaches AG-UI as a vymalo.artifact activity whose content is {name, mimeType,
        // text}; the coder's JSON is in `content.text`.
        let artifact = |name: &str, field: &str| {
            show(
                &run.events,
                &[Arg::Text("n", name), Arg::Text("f", field)],
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact" and .content.name == $n)
    | .content.text | fromjson? | .[$f] // empty] | last // empty"#,
            )
        };
        let (branch, commit) = (artifact("branch", "branch")?, artifact("branch", "commit")?);
        self.check(
            !branch.is_empty() && !commit.is_empty(),
            &format!("branch artifact: {branch} at {}", head(&commit, 10)),
            "no branch artifact with a branch and a commit",
        );
        let passed = artifact("checks", "passed")?;
        self.check(
            passed == "true",
            "the last checks artifact passed",
            &format!(
                "the last checks artifact: passed is '{}', want true",
                or_none(&passed, "absent")
            ),
        );
        let checked = artifact("checks", "commit")?;
        self.check(
            !commit.is_empty() && checked == commit,
            "the last checks artifact is bound to the pushed commit",
            &format!(
                "the last checks artifact commit '{checked}' is not the pushed commit '{commit}'"
            ),
        );
        let url = artifact("pull_request", "url")?;
        let of = artifact("pull_request", "branch")?;
        self.check(
            !url.is_empty() && !branch.is_empty() && of == branch,
            &format!("pull_request artifact for the pushed branch: {url}"),
            &format!("pull_request artifact: url '{url}', branch '{of}', want one for '{branch}'"),
        );
        self.gate(run, repo, &commit)?;
        self.pull_request(repo, &branch)?;
        self.credentials()?;
        Ok(Published {
            checks_tree: artifact("checks", "tree")?,
            clone: self.pushed(repo, &branch, &commit)?,
        })
    }

    /// The gate: the coder's own checks and CI, both on the pushed commit.
    fn gate(&mut self, run: &Run, repo: &str, commit: &str) -> Result<()> {
        let thread = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", &self.thread)])?;
        let gate = jqr(r#"(.job.gate // []) | join("+")"#, &thread.body)?;
        self.check(
            gate == "ci+agent_checks",
            "the job runs under the gates ci and agent_checks",
            &format!(
                "the job's gate is '{}', want ci+agent_checks",
                or_none(&gate, "none")
            ),
        );
        let wanted = or_none(commit, "<commit>");
        let card = jqr(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.check" and .content.source == "agent_checks")
    | "\(.content.status)@\(.content.commit)"] | last // empty"#,
            &run.events,
        )?;
        self.check(
            card == format!("passed@{wanted}"),
            "the agent_checks card passed on the pushed commit",
            &format!(
                "the last agent_checks card is '{}', want passed@{wanted}",
                or_none(&card, "none")
            ),
        );
        let cards = show(
            &run.events,
            &[Arg::Text("p", &format!("/{repo}"))],
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.ci")
    | "\(.content.name)=\(.content.conclusion)@\(.content.sha) \(.content.repository | endswith($p))"] | join(" | ")"#,
        )?;
        let want = format!("mock-ci/build=success@{wanted} true");
        let passed = cards == want;
        self.check(
            passed,
            &format!("one vymalo.ci card: mock-ci/build succeeded on the pushed commit, in {repo}"),
            &format!(
                "the vymalo.ci cards are '{}' (name=conclusion@sha, is it {repo}), want exactly one: {want}",
                or_none(&cards, "none")
            ),
        );
        if !passed {
            self.dump_logs()?;
        }
        Ok(())
    }

    /// The one pull request, on the repository the work reached.
    fn pull_request(&mut self, repo: &str, branch: &str) -> Result<()> {
        let path = format!("/repos/{repo}/pulls");
        let found = self.requests("POST", &path)?;
        let n = jq_or(".requests | length", &found, "?")?;
        self.check(
            n == "1",
            &format!("mock-github saw exactly one POST {path}"),
            &format!("mock-github saw {n} POST {path}, want exactly 1"),
        );
        let from = jqr(".requests[0].body | fromjson | .head // empty", &found)?;
        let into = jqr(".requests[0].body | fromjson | .base // empty", &found)?;
        let name = from.rsplit(':').next().unwrap_or_default();
        self.check(
            !branch.is_empty() && name == branch && into == "main",
            &format!("the pull request is {branch} into main"),
            &format!("the pull request is '{from}' into '{into}', want '{branch}' into main"),
        );
        Ok(())
    }

    /// The branch is on git-server, at the commit the artifact names; its clone.
    fn pushed(&mut self, repo: &str, branch: &str, commit: &str) -> Result<Option<PathBuf>> {
        let url = format!("{}/{repo}.git", self.git_server);
        let heads = format!("refs/heads/{branch}");
        let (_, remote, _) = git(&["ls-remote", "--heads", &url, &heads])?;
        let at = remote.split_whitespace().next().unwrap_or_default();
        self.check(
            !branch.is_empty() && !commit.is_empty() && at == commit,
            &format!("git-server has {branch} of {repo} at the pushed commit"),
            &format!(
                "git-server's {repo} has '{}', want {branch} at '{commit}'",
                or_none(&remote, "no such branch")
            ),
        );
        let mut error = String::new();
        if !branch.is_empty() {
            let clone = self.dir.path().join(format!("{}-branch", self.label));
            let to = clone.display().to_string();
            let args = ["clone", "-q", "--depth", "1", "--branch", branch, &url, &to];
            let (ok, _, said) = git(&args)?;
            if ok {
                return Ok(Some(clone));
            }
            error = said;
        }
        let what = format!("cannot clone {branch} of {repo}: {}", head(&error, 300));
        self.check(false, "", &what);
        Ok(None)
    }

    // --- create-repo ---------------------------------------------------------------------------

    fn create_repo(&mut self, answer: &str) -> Result<()> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let name = format!("fib-{now:x}{:x}", std::process::id());
        let repo = format!("scratch/{name}");
        self.sheet.say("");
        self.sheet.say(format!("== {}: no repository is named, the person asks for {repo}, and answers {answer} (thread {})", self.label, self.thread));
        self.reset_github()?;
        self.a_project_with_no_repository(&name)?;
        let asked = self.a_request_to_create(&name)?;

        let run = self.answer(&asked, answer, "run 3")?;
        let creations = self.requests("POST", CREATIONS)?;
        let n = jq_or(".requests | length", &creations, "?")?;
        self.recorded(&asked, answer)?;
        if answer == "no" {
            self.blocked_again(&run, "nothing was created");
            self.check(
                run.said.contains("I did not create the repository"),
                "the coder says it did not create the repository",
                "the coder does not say it did not create the repository",
            );
            self.check(
                n == "0",
                "mock-github never saw a repository creation",
                &format!("mock-github saw {n} POST {CREATIONS} after the no"),
            );
            self.not_listed(
                &name,
                &format!("git-server never heard of {repo}"),
                &format!("git-server knows {repo} although it was not created"),
            )?;
            return self.no_pull_request();
        }
        self.the_creation(&creations, &n, &name)?;
        let published = self.published(&run, &repo)?;
        self.the_project(&published)?;
        self.the_first_commit(&repo)?;
        self.no_credential_in_the_log()
    }

    fn blocked_again(&mut self, run: &Run, why: &str) {
        self.check(
            run.state == "blocked",
            &format!("the thread is blocked again: {why}"),
            &format!(
                "after the no the thread is '{}', want blocked",
                or_none(&run.state, "unknown")
            ),
        );
    }

    fn no_pull_request(&mut self) -> Result<()> {
        let pulls = self.count("POST", ANY_PULL)?;
        self.check(
            pulls == "0",
            "no pull request was opened",
            "a pull request was opened after the no",
        );
        Ok(())
    }

    /// The project is built and checked; the coder asks where to put it (a plain question: nothing to
    /// choose from).
    fn a_project_with_no_repository(&mut self, name: &str) -> Result<()> {
        let first = self.first_message(&format!("Write a fib.sh that prints the first 7 Fibonacci numbers. I'll give you a repo later. [mock:create-repo] {name}"))?;
        let run = self.stream(&first, "run 1")?;
        self.stopped_to_ask(
            &run,
            "the coder built the project and asks where to put it",
            "the first message",
        )?;
        self.check(
            run.said.contains("where should it go"),
            "the coder's question is about where the project should go",
            "the coder's words do not ask where the project should go",
        );
        let nothing =
            self.count("POST", ANY_PULL)? == "0" && self.count("POST", ANY_CREATION)? == "0";
        self.check(
            nothing,
            "nothing has left the coder: no pull request, no repository created",
            "a pull request or a repository was made before the person named one",
        );
        self.not_listed(
            name,
            &format!("git-server has not heard of scratch/{name}"),
            &format!("git-server knows scratch/{name} before the person named it"),
        )
    }

    /// The person asks for a repository in words; the coder calls create_repository, whose question the
    /// tool writes.
    fn a_request_to_create(&mut self, name: &str) -> Result<Asked> {
        let next = self.message(&format!("Create scratch/{name} and put it there"), "{}")?;
        let run = self.stream(&next, "run 2")?;
        self.stopped_to_ask(&run, "the coder asks for consent", "the request")?;
        let asked = self.expect_consent(&run, &format!("Create scratch/{name}"))?;
        let words = format!("{} {}", asked.intro, run.said);
        let question = format!("May I create the repository scratch/{name} on");
        let promised = words
            .find(&question)
            .is_some_and(|at| words[at..].contains("It will be private and empty"));
        self.check(
            promised,
            "the question names the repository and says it will be private and empty",
            &format!("neither the set's intro ('{}') nor the coder's words hold the question '{question} ... It will be private and empty'", head(&asked.intro, 300)),
        );
        let n = self.count("POST", CREATIONS)?;
        self.check(
            n == "0",
            &format!("nothing was created while the person had not answered (no POST {CREATIONS})"),
            &format!("mock-github saw {n} POST {CREATIONS} before the answer"),
        );
        self.not_listed(
            name,
            &format!("git-server has not heard of scratch/{name} yet"),
            &format!("git-server knows scratch/{name} before it was created"),
        )?;
        Ok(asked)
    }

    /// Exactly one creation, after the answer (it was 0 before), private, for that name, empty.
    fn the_creation(&mut self, creations: &str, n: &str, name: &str) -> Result<()> {
        self.check(
            n == "1",
            &format!("mock-github saw exactly one POST {CREATIONS}, after the answer"),
            &format!("mock-github saw {n} POST {CREATIONS}, want exactly 1"),
        );
        let of = |member: &str| {
            let program = format!(".requests[0].body | fromjson | {member}");
            jqr(&program, creations)
        };
        let created = of(".name // empty")?;
        self.check(
            created == name,
            &format!("the repository created is {name}"),
            &format!("the repository created is '{created}', want '{name}'"),
        );
        let private = of(".private | tostring")?;
        self.check(
            private == "true",
            "it was created private",
            &format!("private is '{private}', want true"),
        );
        let init = of(".auto_init | tostring")?;
        self.check(
            init == "false",
            "it was created empty (auto_init false)",
            &format!("auto_init is '{init}', want false"),
        );
        Ok(())
    }

    /// What is on the branch is the project that was checked.
    fn the_project(&mut self, published: &Published) -> Result<()> {
        let Some(clone) = &published.clone else {
            return Ok(());
        };
        let script = clone.join("fib.sh");
        let content = read_or_missing(&script);
        let prints = Command::new("sh")
            .arg(&script)
            .stdin(Stdio::null())
            .output()
            .context("run fib.sh")?;
        let prints = String::from_utf8_lossy(&prints.stdout);
        self.check(
            content == "echo 0 1 1 2 3 5 8" && prints.trim_end_matches('\n') == "0 1 1 2 3 5 8",
            "fib.sh on the branch is the project's and prints the first 7 Fibonacci numbers",
            &format!("fib.sh on the branch is '{content}', want 'echo 0 1 1 2 3 5 8'"),
        );
        let tree = tree_of(clone)?;
        let checked = &published.checks_tree;
        self.check(
            !tree.is_empty() && tree == *checked,
            "the tree that was checked in the scratch project is the tree that was pushed",
            &format!("the pushed tree is '{tree}', the checks ran on '{checked}'"),
        );
        Ok(())
    }

    fn the_first_commit(&mut self, repo: &str) -> Result<()> {
        let main = self.dir.path().join("main");
        let to = main.display().to_string();
        let url = format!("{}/{repo}.git", self.git_server);
        let (ok, _, said) = git(&["clone", "-q", "--branch", "main", &url, &to])?;
        if !ok {
            let what = format!("cannot clone main of {repo}: {}", head(&said, 300));
            self.check(false, "", &what);
            return Ok(());
        }
        let tree = tree_of(&main)?;
        let (ok, commits, _) = git(&["-C", &to, "rev-list", "--count", "HEAD"])?;
        let commits = if ok { commits } else { "?".into() };
        self.check(
            tree == EMPTY_TREE && commits == "1",
            "main is the one empty commit the coder gave the new repository",
            &format!(
                "main has {commits} commit(s) and the tree '{tree}', want the one empty commit"
            ),
        );
        Ok(())
    }

    /// The credential never went through the orchestrator.
    fn no_credential_in_the_log(&mut self) -> Result<()> {
        let export = self.rpc.export(&self.thread)?;
        if !export.ok() {
            let what = format!("exportThread {}: {}", self.thread, head(&export.error, 300));
            self.check(false, "", &what);
            return Ok(());
        }
        let secrets = [
            "dev-github-token",
            "ghs_mockinstallationtoken",
            "PRIVATE KEY",
        ];
        self.check(
            !secrets.iter().any(|secret| export.body.contains(secret)),
            "no GitHub credential is in the thread's export",
            "the thread's export holds a GitHub credential",
        );
        Ok(())
    }

    // --- second-repo ---------------------------------------------------------------------------

    fn second_repo(&mut self, answer: &str) -> Result<()> {
        let repo = "local/sandbox";
        self.sheet.say("");
        self.sheet.say(format!("== {}: local/library joins the workspace only if the person says yes, and they say {answer} (thread {})", self.label, self.thread));
        self.reset_github()?;
        let before = self.library_requests()?;
        if answer == "yes" {
            self.a_base_of_its_own(repo)?;
        }
        let asked = self.a_request_to_add(repo)?;
        self.library_was(
            before,
            "not checking when local/library was asked for",
            " (set GIT_SERVER_LOGS)",
            "git-server was not asked for local/library before the person answered",
            "before the person answered",
        )?;

        let run = self.answer(&asked, answer, "run 2")?;
        let after = self.library_requests()?;
        self.recorded(&asked, answer)?;
        if answer == "no" {
            self.blocked_again(&run, "the coder could not use the library");
            self.check(
                run.said.contains("I could not add the library repository"),
                "the coder tells the person it could not add the library",
                "the coder does not say it could not add the library",
            );
            self.library_was(
                before,
                "not checking that local/library was never asked for",
                "",
                "git-server was never asked for local/library",
                "after the no",
            )?;
            return self.no_pull_request();
        }
        let published = self.published(&run, repo)?;
        if let Some(clone) = &published.clone {
            let content = read_or_missing(&clone.join("hello.txt"));
            self.check(
                content == "hello from library",
                "hello.txt on the branch is the library's greeting",
                &format!("hello.txt on the branch is '{content}', want 'hello from library'"),
            );
        }
        let Some(before) = before else {
            self.skip("git-server's log is not readable here: not checking that local/library was asked for after the answer");
            return Ok(());
        };
        let more = after.unwrap_or(0).saturating_sub(before);
        self.check(
            more > 0,
            &format!("git-server was asked for local/library after the yes ({more} request(s))"),
            "git-server was never asked for local/library, although the person said yes",
        );
        Ok(())
    }

    /// A base of this run's own on main: git dates have one-second resolution, and a commit belongs to
    /// the first job that pushed it, so a push identical to an earlier run's would never hear its CI
    /// report. The tree is unchanged.
    fn a_base_of_its_own(&mut self, repo: &str) -> Result<()> {
        let base = self.dir.path().join("base").display().to_string();
        let url = format!("{}/{repo}.git", self.git_server);
        let message = format!("workspace-e2e base for thread {}", self.thread);
        let steps: [&[&str]; 3] = [
            &[
                "clone", "-q", "--depth", "1", "--branch", "main", &url, &base,
            ],
            &[
                "-C",
                &base,
                "-c",
                "user.name=workspace-e2e",
                "-c",
                "user.email=workspace-e2e@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                &message,
            ],
            &["-C", &base, "push", "-q", "origin", "HEAD:main"],
        ];
        let mut error = None;
        for step in steps {
            let (ok, _, said) = git(step)?;
            if !ok {
                error = Some(said);
                break;
            }
        }
        let said = error.as_deref().unwrap_or_default();
        self.check(
            error.is_none(),
            &format!("main of {repo} is at a base of this run's own"),
            &format!(
                "cannot give this run a base of its own on main: {}",
                head(said, 300)
            ),
        );
        Ok(())
    }

    /// The coder prepares the sandbox and asks whether it may add the library.
    fn a_request_to_add(&mut self, repo: &str) -> Result<Asked> {
        let first = self.first_message(&format!("In {}/{repo}.git (base branch main), put our shared greeting into hello.txt. [mock:second-repo]", self.repo_base))?;
        let run = self.stream(&first, "run 1")?;
        self.stopped_to_ask(
            &run,
            "the coder asks whether it may add local/library",
            "the first message",
        )?;
        let asked = self.expect_consent(&run, "Yes, add local/library")?;
        let words = format!("{} {}", asked.intro, run.said);
        self.check(
            words.contains("May I add the repository local/library"),
            "the question names local/library",
            "neither the set's intro nor the coder's words hold the question 'May I add the repository local/library'",
        );
        // The reason the model gave is in the set's intro, after the lead.
        let reason = r#"The agent says why: "the shared greeting lives in greeting.txt there""#;
        self.check(
            words.contains(reason),
            "the set's intro quotes the reason",
            &format!(
                "neither the set's intro ('{}') nor the words quote the reason",
                head(&asked.intro, 200)
            ),
        );
        let pulls = self.count("POST", ANY_PULL)?;
        self.check(
            pulls == "0",
            "no pull request was opened while the coder waits for the answer",
            "a pull request was opened before the person answered",
        );
        Ok(asked)
    }

    /// git-server was not asked for the library since `before`.
    fn library_was(
        &mut self,
        before: Option<u64>,
        skipped: &str,
        hint: &str,
        ok: &str,
        when: &str,
    ) -> Result<()> {
        let Some(before) = before else {
            self.skip(&format!(
                "git-server's log is not readable here{hint}: {skipped}"
            ));
            return Ok(());
        };
        let otherwise = match self.library_requests()? {
            Some(now) if now == before => None,
            Some(now) => Some(format!(
                "git-server was asked for local/library {} time(s) {when}",
                now.saturating_sub(before)
            )),
            None => Some("git-server's log can no longer be read".into()),
        };
        self.check(
            otherwise.is_none(),
            ok,
            otherwise.as_deref().unwrap_or_default(),
        );
        Ok(())
    }
}

fn read_or_missing(file: &Path) -> String {
    std::fs::read(file).map_or_else(
        |_| "<missing>".into(),
        |bytes| {
            String::from_utf8_lossy(&bytes)
                .trim_end_matches('\n')
                .to_string()
        },
    )
}

fn tree_of(clone: &Path) -> Result<String> {
    let clone = clone.display().to_string();
    Ok(git(&["-C", &clone, "rev-parse", "HEAD^{tree}"])?.1)
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    fn scenario(vars: &[(&str, &str)], sheet: &mut Sheet) -> Result<i32> {
        let mut all = vec![
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
            ("GIT_SERVER_LOGS", "echo GET /local/library.git"),
        ];
        all.extend(vars);
        run_with(&Env::of(&all), sheet, vec!["no-such-docker".into()])
    }

    /// A stack whose thread is done, and whose coder never asks.
    fn stack() -> Result<String> {
        answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"adam"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
            } else if path.ends_with("connectThread") {
                "[]"
            } else {
                r#"{"state":"done","requests":[]}"#
            };
            (200, body.into())
        })
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = stack()?;
        let mut sheet = Sheet::new();
        let vars = [
            ("BASE_URL", base.as_str()),
            ("MOCK_GITHUB_URL", &base),
            ("GIT_SERVER_URL", &base),
            ("SCENARIOS", "create-repo second-repo-no"),
        ];
        assert_eq!(scenario(&vars, &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(
            said(
                "FAIL create-repo: after the first message the run ended 'success' and the thread is 'done'"
            ),
            "{:?}",
            sheet.lines
        );
        assert!(said("NOTE create-repo: answering with text"));
        assert!(said(
            "FAIL create-repo: mock-github saw 0 POST /orgs/scratch/repos, want exactly 1"
        ));
        assert!(said("ok   create-repo: the thread ended done"));
        assert!(said("FAIL create-repo: cannot clone main of"));
        assert!(said(
            "ok   second-repo-no: git-server was never asked for local/library"
        ));
        assert!(said(
            "FAIL second-repo-no: after the no the thread is 'done', want blocked"
        ));
        assert!(said("workspace e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_stack_that_does_not_answer_ends_the_scenario() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(
            scenario(&[("BASE_URL", "http://127.0.0.1:1")], &mut sheet)?,
            1
        );
        assert_eq!(sheet.lines.len(), 3, "{:?}", sheet.lines);
        Ok(())
    }

    #[test]
    fn what_it_does_not_know_is_refused() -> Result<()> {
        for var in [("SCENARIOS", "create-repo nope"), ("GITHUB_AUTH", "none")] {
            assert_eq!(scenario(&[var], &mut Sheet::new())?, 2);
        }
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&[("CATALOG_FILE", "/nowhere")], &mut sheet)?, 1);
        Ok(())
    }

    #[test]
    fn a_live_delta_replaces_from_its_offset() -> Result<()> {
        let events = r#"[
            {"type":"TEXT_MESSAGE_START","role":"assistant","messageId":"m"},
            {"type":"TEXT_MESSAGE_CONTENT","messageId":"m","delta":"where shold"},
            {"type":"TEXT_MESSAGE_CONTENT","messageId":"m","delta":"should it go","metadata":{"vymalo.live":{"offset":6}}},
            {"type":"TEXT_MESSAGE_CONTENT","messageId":"other","delta":"no"}]"#;
        assert_eq!(jqr(SAID, events)?, "where should it go");
        Ok(())
    }

    #[test]
    fn the_first_message_carries_the_catalog_and_its_lock() -> Result<()> {
        let props = catalog_props(&Env::of(&[]), &mut Sheet::new())?;
        let whole = r#".["vymalo.uiCatalog"] | .catalogId == .catalog.catalogId and .digest != null and .version != null and .catalog.protocolVersion == "1.0""#;
        assert!(holds(&props, &[], whole)?);
        Ok(())
    }
}
