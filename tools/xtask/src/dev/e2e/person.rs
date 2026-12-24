//! A person links their GitHub account, and the REAL coder asks GitHub as that person before it
//! clones or pushes (ADR 0064, docs/api/person-v1.md): the assertion, the link, the lease and the
//! check, both halves together.
//!
//! `cargo xtask dev e2e person` needs the `app` profile and docker. The agent is `coder-person`
//! (dev/agents.yaml), a second coder of the same image that lists `identity/v1` and holds a lease
//! key. GitHub is `mock-github-person` (dev/wiremock/github-person): it knows two accounts, `ada`,
//! who may push to `local/sandbox`, and `rea`, who may only read it. `local/library` is on the git
//! server and neither can see it. The people are `linker@example.com` (ada) and
//! `linker-reader@example.com` (rea); the scenario plays the browser of the authorization, because
//! the mock's address is a name of the compose network. The model script is `[mock:person]`
//! (dev/wiremock/coder-person), the same steps whoever asks: what differs is what the coder does.
//!
//! What it checks:
//! * UNLINKED: refused, the step says that no GitHub account is linked, and GitHub is not asked;
//! * LINKED: `local/sandbox` is cloned, changed and pushed for ada, and a pull request is opened. The
//!   first token ends in 90 s, so it was refreshed, once, before a lease handed it out, and every
//!   question carried the new one;
//! * NOT VISIBLE: `local/library` is refused and the coder sent the git server nothing about it;
//! * READ ONLY: rea's clone works, the push is refused, no branch appears, and the thread waits for rea;
//! * REJECTED: a 401 from GitHub ends the lease; the next try asks for one new lease and works;
//! * GITHUB DOWN (the container is stopped): refused, with nothing cloned. The coder holds a
//!   credential of its own (`GITHUB_TOKEN`), which would have worked, and does not use it;
//! * DELETING A THREAD leaves the link; UNLINKING deletes the grant at GitHub, and the next message
//!   is refused as the first was;
//! * NO TOKEN: none of the mock's tokens (each holds `sentinel-person-token`) is in an answer, a
//!   frame, an export, a model request, a log or a dump of the two databases, taken while the
//!   accounts are linked.
//!
//! The git server's own access log is the proof of what was cloned and pushed: only lines from the
//! address of `coder-person` count, since `mock-ci` polls the same repositories.
//!
//! What it does not prove: the live GitHub, the web's page `/links` in a browser, and the renewal of a
//! lease (dev/orchestrator.yaml turns it off: the pinned coder refuses an answer that offers it).
//!
//! It EMPTIES the request journals of `mock-github-person` and `mock-openai`, removes both links
//! first and last, and stops and starts `mock-github-person`. Variables: `BASE_URL`, `EDGE_PORT`
//! (8080), `MOCK_GITHUB_PERSON_URL`, `MOCK_GITHUB_PERSON_PORT` (8109), `MOCK_OPENAI_URL`,
//! `MOCK_OPENAI_PORT` (8091), `GIT_SERVER_URL`, `GIT_SERVER_PORT` (8093), `TIMEOUT` (180, the
//! seconds to wait for a thread to stop), `RPC_TIMEOUT` (60). Needs curl, jq, git and docker.

use std::process::Command;
use std::time::Duration;

use anyhow::{Context, Result};

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header};
use super::{
    Env, Sheet, Stop, empty_journal, fetch, finished, jq, jqr, require_agents, require_tools,
    run_message, uuid, wait_state,
};

const AGENT: &str = "coder-person";
const MOCK: &str = "mock-github-person";
const ADA: &str = "linker@example.com";
const REA: &str = "linker-reader@example.com";
const REDIRECT: &str = "http://127.0.0.1:8080/links";
/// `links.github.webUrl` of dev/orchestrator.yaml: the mock, by its name on the compose network.
const WEB: &str = "http://mock-github-person:8080";
/// What every token of the mock holds.
const SENTINEL: &str = "sentinel-person-token";
const CLONE: &str = "Prepare the workspace";
const PUSH: &str = "Commit and push";
const EVERY: Duration = Duration::from_secs(1);

struct Stack {
    ada: Rpc,
    rea: Rpc,
    docker: Docker,
    github: String,
    openai: String,
    git: String,
    timeout: u64,
    /// The address of `coder-person`, as the git server logs it.
    coder: String,
    /// Everything the API said to either person.
    seen: String,
}

/// One message to the coder, to its end.
struct Asked {
    thread: String,
    state: String,
    export: String,
}

impl Asked {
    /// What the steps labelled `label` ended with, oldest first, one line for each step.
    fn said(&self, label: &str) -> Result<Vec<String>> {
        let (_, lines) = jq(
            &[
                "-r",
                "--arg",
                "l",
                label,
                r#"reduce (.events[] | select(.kind == "agent_step") | .data) as $d ({order: [], step: {}};
                     (if .step[$d.id] then . else .order += [$d.id] end) | .step[$d.id] += ($d | with_entries(select(.value != null))))
                   | .order[] as $id | .step[$id] | select(.label == $l) | (.output.text // "" | gsub("\n"; " "))"#,
            ],
            &self.export,
        )?;
        Ok(lines.lines().map(String::from).collect())
    }
}

/// Whether a line of the git server's access log is a request of `address` about `repo`.
fn asks_about(line: &str, address: &str, repo: &str) -> bool {
    // compose puts `git-server-1  | ` before the line, which begins with the address.
    let line = line.split_once("| ").map_or(line, |(_, rest)| rest);
    !address.is_empty()
        && line.split_whitespace().next() == Some(address)
        && line.contains(&format!("/{repo}.git/"))
}

impl Stack {
    fn of(env: &Env, docker: Docker) -> Result<Self> {
        let at = |port: &str, default: &str| format!("http://127.0.0.1:{}", env.or(port, default));
        let base = env.url("BASE_URL", &at("EDGE_PORT", "8080"));
        // A developer's AUTH_BEARER or OIDC_ROLES would make both people one, or take their role.
        let env = env.without(&["AUTH_BEARER", "OIDC_ROLES"]);
        Ok(Self {
            ada: Rpc::new(&env, &base, auth_header(&env, ADA)?)?,
            rea: Rpc::new(&env, &base, auth_header(&env, REA)?)?,
            docker,
            github: env.url(
                "MOCK_GITHUB_PERSON_URL",
                &at("MOCK_GITHUB_PERSON_PORT", "8109"),
            ),
            openai: env.url("MOCK_OPENAI_URL", &at("MOCK_OPENAI_PORT", "8091")),
            git: env.url("GIT_SERVER_URL", &at("GIT_SERVER_PORT", "8093")),
            timeout: env.seconds("TIMEOUT", 180)?,
            coder: String::new(),
            seen: String::new(),
        })
    }

    fn person(&self, who: &str) -> &Rpc {
        if who == ADA { &self.ada } else { &self.rea }
    }

    fn call(&mut self, who: &str, procedure: &str, args: &[Arg]) -> Result<Reply> {
        let reply = self.person(who).call(procedure, args)?;
        self.seen.push_str(&reply.body);
        self.seen.push('\n');
        Ok(reply)
    }

    /// The person asks, in a thread of its own, for the change to `repo`.
    fn ask(&mut self, who: &str, repo: &str) -> Result<Asked> {
        let thread = uuid()?;
        let text = format!(
            "[mock:person] In http://git-server:8080/{repo}.git (base branch main), add hello.txt containing hello."
        );
        let (_, run) = run_message(self.person(who), AGENT, &thread, &text, "{}", self.timeout)?;
        let state = wait_state(self.person(who), &thread, EVERY, self.timeout)?;
        let export = self.person(who).export_or(&thread, r#"{"events":[]}"#)?;
        let frames = self.person(who).log_of(&thread)?;
        for text in [&run.body, &run.error, &frames, &export] {
            self.seen.push_str(text);
            self.seen.push('\n');
        }
        Ok(Asked {
            thread,
            state,
            export,
        })
    }

    /// The requests of `coder-person` about `repo` in the git server's log.
    fn git_requests(&self, repo: &str) -> Result<Vec<String>> {
        Ok(self
            .log("git-server")?
            .lines()
            .filter(|line| asks_about(line, &self.coder, repo))
            .map(String::from)
            .collect())
    }

    fn log(&self, service: &str) -> Result<String> {
        let out = self.docker.app(&["logs", "--no-color", service])?;
        Ok(String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned())
    }

    /// How many leases the orchestrator says it handed out for the thread.
    fn leases(&self, thread: &str) -> Result<usize> {
        Ok(self
            .log("orchestrator")?
            .lines()
            .filter(|l| {
                l.contains("a lease of a person's GitHub token was handed out")
                    && l.contains(thread)
            })
            .count())
    }

    /// The branches of `local/sandbox`, one `<sha> <ref>` a line.
    fn branches(&self) -> Result<String> {
        let out = Command::new("git")
            .args(["ls-remote", "--heads"])
            .arg(format!("{}/local/sandbox.git", self.git))
            .output()
            .context("run git")?;
        anyhow::ensure!(
            out.status.success(),
            "git ls-remote of local/sandbox failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// What `program` (jq) makes of the mock GitHub's journal, oldest request first.
    fn journal(&self, program: &str) -> Result<String> {
        let journal = fetch(&format!("{}/__admin/requests", self.github))?;
        jqr(
            &format!("[.requests | reverse | .[].request] | {program}"),
            &journal,
        )
    }

    fn link_state(&mut self, who: &str) -> Result<String> {
        let reply = self.call(who, "listMyLinks", &[])?;
        jqr(
            r#""\(.github.available) \(.github.state) \(.github.login // "-")""#,
            &reply.body,
        )
    }

    /// Whether the container of the mock GitHub came up again.
    fn start_mock(&self) -> Result<bool> {
        let up = ["up", "-d", "--no-build", "--no-deps", "--wait", MOCK];
        Ok(self.docker.app(&up)?.status.success())
    }
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, sheet, Docker::of(vec!["docker".into()]));
    finished(sheet, body, "person e2e")
}

fn body(env: &Env, sheet: &mut Sheet, docker: Docker) -> Result<()> {
    require_tools(&["curl", "jq", "git"])?;
    if !docker.found() {
        eprintln!("docker is required and was not found: the git server's log is the proof");
        return Err(Stop(2).into());
    }
    let mut stack = Stack::of(env, docker)?;
    require_agents(&stack.ada, &[AGENT])?;
    let id = stack
        .docker
        .app(&["ps", "-q", AGENT])
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())?;
    stack.coder = stack.docker.said(&[
        "inspect",
        "-f",
        "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}",
        &id,
    ])?;
    if stack.coder.is_empty() {
        eprintln!("no address of the container of {AGENT}: is the stack the one of compose.yaml?");
        return Err(Stop(2).into());
    }

    // A run that was killed may have left the links: `force` removes them whatever GitHub says.
    for who in [ADA, REA] {
        stack.call(who, "deleteGithubLink", &[Arg::Json("force", "true")])?;
    }
    for mock in [stack.github.clone(), stack.openai.clone()] {
        empty_journal(sheet, &mock)?;
    }

    unlinked(&mut stack, sheet, "nothing was ever linked")?;
    link(&mut stack, sheet, ADA, "ada")?;
    link(&mut stack, sheet, REA, "rea")?;
    let worked = may_push(&mut stack, sheet)?;
    not_visible(&mut stack, sheet)?;
    read_only(&mut stack, sheet)?;
    rejected_token(&mut stack, sheet)?;
    github_down(&mut stack, sheet)?;
    deleted_thread(&mut stack, sheet, &worked)?;
    let dumps = databases(&stack, sheet)?;
    unlink(&mut stack, sheet)?;
    unlinked(&mut stack, sheet, "after the unlink")?;
    stack.call(REA, "deleteGithubLink", &[])?;
    no_token(&stack, sheet, dumps)
}

/// A person with no link: refused, told why, and nobody is asked anything.
fn unlinked(stack: &mut Stack, sheet: &mut Sheet, when: &str) -> Result<()> {
    sheet.say(format!("== no link ({when})"));
    sheet.expect(
        "listMyLinks: GitHub can be linked and is not",
        &stack.link_state(ADA)?,
        "true unlinked -",
    );
    let asked_before = stack.journal(REPO_QUESTIONS)?;
    let git_before = stack.git_requests("local/sandbox")?.len();
    let asked = stack.ask(ADA, "local/sandbox")?;
    refused(
        sheet,
        &asked,
        CLONE,
        "the person has not linked a GitHub account",
        "done",
    )?;
    sheet.expect(
        "GitHub was not asked about the repository",
        &stack.journal(REPO_QUESTIONS)?,
        &asked_before,
    );
    sheet.expect(
        "the git server: the coder sent it nothing",
        &(stack.git_requests("local/sandbox")?.len() - git_before).to_string(),
        "0",
    );
    Ok(())
}

/// The questions about a repository in the mock's journal.
const REPO_QUESTIONS: &str =
    r#"[.[] | select(.method == "GET" and (.url | startswith("/repos/")))] | length"#;

/// The one step `label` was refused with `why`, and the thread ended `ends`.
fn refused(sheet: &mut Sheet, asked: &Asked, label: &str, why: &str, ends: &str) -> Result<()> {
    sheet.expect(&format!("the thread ends {ends}"), &asked.state, ends);
    let said = asked.said(label)?;
    sheet.check(
        matches!(said.as_slice(), [one] if one.contains(why) && one.contains("tell the person")),
        &format!("'{label}' was refused: {why}"),
        &format!("'{label}' was not refused with '{why}': {said:?}"),
    );
    Ok(())
}

/// Links the account `login`: start, the browser's visit to GitHub, complete.
fn link(stack: &mut Stack, sheet: &mut Sheet, who: &str, login: &str) -> Result<()> {
    sheet.say(format!("== {login} links the account"));
    let body = jq(&["-nc", "--arg", "r", REDIRECT, "{redirectUri: $r}"], "")?.1;
    let started = stack.call(who, "startGithubLink", &[Arg::Json("body", &body)])?;
    let url = jqr(".authorizeUrl // empty", &started.body)?;
    let Some(path) = url.strip_prefix(WEB) else {
        sheet.bad(&format!(
            "startGithubLink gave no address at {WEB}: '{url}' {}",
            started.error
        ));
        return Err(Stop(1).into());
    };
    let visited = Command::new("curl")
        .args(["-s", "-o", "/dev/null", "--max-time", "30"])
        .args(["-w", "%{redirect_url}"])
        .arg(format!("{}{path}&login={login}", stack.github))
        .output()
        .context("run curl")?;
    let back = String::from_utf8_lossy(&visited.stdout).into_owned();
    let answer = back
        .strip_prefix(&format!("{REDIRECT}?code="))
        .and_then(|rest| rest.split_once("&state="));
    let Some((code, state)) = answer else {
        sheet.bad(&format!(
            "GitHub did not send the browser back to {REDIRECT} with a code and a state: '{back}'"
        ));
        return Err(Stop(1).into());
    };
    let body = jq(
        &[
            "-nc",
            "--arg",
            "c",
            code,
            "--arg",
            "s",
            state,
            "{code: $c, state: $s}",
        ],
        "",
    )?
    .1;
    stack.call(who, "completeGithubLink", &[Arg::Json("body", &body)])?;
    sheet.expect(
        &format!("listMyLinks: {login} is linked"),
        &stack.link_state(who)?,
        &format!("true linked {login}"),
    );
    Ok(())
}

/// Ada on the repository she may push to: cloned, changed, pushed. Gives the thread.
fn may_push(stack: &mut Stack, sheet: &mut Sheet) -> Result<String> {
    sheet.say("== ada may push to local/sandbox");
    let before = stack.git_requests("local/sandbox")?.len();
    let asked = stack.ask(ADA, "local/sandbox")?;
    sheet.expect("the thread ends done", &asked.state, "done");
    let said = asked.said(CLONE)?.join(" | ");
    sheet.check(
        said.contains("Worktree ready."),
        "the workspace is ready",
        &format!("the workspace is not ready: {said}"),
    );
    let requests = stack.git_requests("local/sandbox")?;
    sheet.check(
        requests
            .iter()
            .skip(before)
            .any(|l| l.contains("git-upload-pack")),
        "the git server: the coder cloned",
        &format!("the git server saw no clone of the coder: {requests:?}"),
    );
    let commit = jqr(
        r#"[.events[] | select(.kind == "artifact" and .data.name == "branch") | .data.data // (.data.text | fromjson? // {}) | .commit // empty] | last // empty"#,
        &asked.export,
    )?;
    sheet.check(
        !commit.is_empty() && stack.branches()?.contains(&commit),
        "the git server has the commit on a branch",
        &format!(
            "no branch has the commit '{commit}': {}",
            asked.said(PUSH)?.join(" | ")
        ),
    );

    // Before anything was handed out, the first token (90 s) was traded for the second.
    let trades = format!(
        r#"[.[] | select((.url == "/login/oauth/access_token" and (.body | contains("grant_type=refresh_token") and contains("{SENTINEL}-ada-")))
              or (.url == "/repos/local/sandbox" and (.headers.Authorization // "" | contains("{SENTINEL}-ada-"))))
            | if .method == "POST" then "refresh" else (.headers.Authorization | ltrimstr("Bearer {SENTINEL}-ada-")) end]"#
    );
    sheet.expect(
        "one refresh, before the first question",
        &stack.journal(&format!(
            r#"{trades} | "\(.[0]) \(map(select(. == "refresh")) | length)""#
        ))?,
        "refresh 1",
    );
    sheet.expect(
        "every question about the repository carried ada's new token",
        &stack.journal(&format!(
            r#"{trades} | map(select(. != "refresh")) | unique | join(" ")"#
        ))?,
        "access-2",
    );
    sheet.expect(
        "one lease served the clone and the push",
        &stack.leases(&asked.thread)?.to_string(),
        "1",
    );
    Ok(asked.thread)
}

/// Ada on a repository GitHub says is not there for her.
fn not_visible(stack: &mut Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== ada cannot see local/library");
    // The log is the container's whole life: only what this run adds counts.
    let before = stack.git_requests("local/library")?.len();
    let asked = stack.ask(ADA, "local/library")?;
    refused(
        sheet,
        &asked,
        CLONE,
        "the person may not read this repository",
        "done",
    )?;
    let requests = stack.git_requests("local/library")?;
    sheet.check(
        requests.len() == before,
        "the git server: the coder sent it nothing about local/library",
        &format!("the coder reached local/library: {requests:?}"),
    );
    Ok(())
}

/// Rea, who may read and not push.
fn read_only(stack: &mut Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== rea may read local/sandbox and not push");
    let before = stack.branches()?;
    let asked = stack.ask(REA, "local/sandbox")?;
    let said = asked.said(CLONE)?.join(" | ");
    sheet.check(
        said.contains("Worktree ready."),
        "the clone is allowed",
        &format!("the clone was not allowed: {said}"),
    );
    // Work that has no pull request is a question to the person: the thread waits for them.
    refused(
        sheet,
        &asked,
        PUSH,
        "the person may not write this repository",
        "blocked",
    )?;
    sheet.expect(
        "the git server: the branches are what they were",
        &stack.branches()?,
        &before,
    );
    Ok(())
}

/// GitHub answers one question with 401.
fn rejected_token(stack: &mut Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== GitHub rejects the token once");
    let armed = Command::new("curl")
        .args(["-s", "-o", "/dev/null", "-w", "%{http_code}"])
        .args([
            "--max-time",
            "30",
            "-X",
            "PUT",
            "-d",
            r#"{"state":"armed"}"#,
        ])
        .arg(format!(
            "{}/__admin/scenarios/person-token-rejected/state",
            stack.github
        ))
        .output()
        .context("run curl")?;
    sheet.expect(
        "the mock will answer the next question 401",
        &String::from_utf8_lossy(&armed.stdout),
        "200",
    );
    let asked = stack.ask(ADA, "local/sandbox")?;
    sheet.expect("the thread ends done", &asked.state, "done");
    let said = asked.said(CLONE)?;
    sheet.check(
        matches!(said.as_slice(), [first, second]
            if first.contains("GitHub does not accept the person's token")
                && second.contains("Worktree ready.")),
        "the first try is refused, the second works",
        &format!("want a refusal of the token, then a workspace: {said:?}"),
    );
    sheet.expect(
        "the 401 led to one new lease",
        &stack.leases(&asked.thread)?.to_string(),
        "2",
    );
    Ok(())
}

/// GitHub is not there: a refusal, never the coder's own credential.
fn github_down(stack: &mut Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== GitHub is down");
    let before = stack.git_requests("local/sandbox")?.len();
    let stopped = stack.docker.app(&["stop", MOCK])?.status.success();
    sheet.check(
        stopped,
        "the mock GitHub is stopped",
        "docker compose could not stop the mock GitHub",
    );
    let asked = stack.ask(ADA, "local/sandbox");
    // Whatever happened, the stack gets its mock back before anything is judged.
    let started = stack.start_mock()?;
    // The coder tries five times, then gives up with the refusal as its reason.
    refused(
        sheet,
        &asked?,
        CLONE,
        "GitHub cannot be asked right now",
        "failed",
    )?;
    sheet.expect(
        "the git server: the coder sent it nothing",
        &(stack.git_requests("local/sandbox")?.len() - before).to_string(),
        "0",
    );
    sheet.check(
        started,
        "the mock GitHub is up again",
        "the mock GitHub did not start again",
    );
    Ok(())
}

fn deleted_thread(stack: &mut Stack, sheet: &mut Sheet, thread: &str) -> Result<()> {
    sheet.say("== a deleted thread leaves the link");
    let args = [Arg::Text("threadId", thread)];
    let deleted = stack.call(ADA, "deleteThread", &args)?;
    sheet.check(
        deleted.ok(),
        "the thread is deleted",
        &format!("the thread was not deleted: {}", deleted.error),
    );
    sheet.expect(
        "ada is still linked",
        &stack.link_state(ADA)?,
        "true linked ada",
    );
    Ok(())
}

fn unlink(stack: &mut Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== ada unlinks");
    let reply = stack.call(ADA, "deleteGithubLink", &[])?;
    sheet.expect(
        "deleteGithubLink says it was revoked at GitHub",
        &jqr(".revokedAtGitHub", &reply.body)?,
        "true",
    );
    sheet.expect(
        "GitHub was told to delete the grant, once",
        &stack.journal(
            r#"[.[] | select(.method == "DELETE" and (.url | endswith("/grant")))] | length"#,
        )?,
        "1",
    );
    Ok(())
}

/// The two databases as text, while both accounts are linked.
fn databases(stack: &Stack, sheet: &mut Sheet) -> Result<Vec<(String, String)>> {
    let mut dumps = Vec::new();
    for (service, name, table) in [
        ("postgres", "orch", "account_links"),
        ("agents-postgres", "agents", "adam_"),
    ] {
        let out = stack.docker.app(&[
            "exec",
            "-T",
            service,
            "pg_dump",
            "-U",
            "postgres",
            "--inserts",
            name,
        ])?;
        let dump = String::from_utf8_lossy(&out.stdout).into_owned();
        sheet.check(
            out.status.success() && dump.contains(table),
            &format!("the database {name} was dumped"),
            &format!(
                "the database {name} was not dumped: {}",
                String::from_utf8_lossy(&out.stderr).trim_end()
            ),
        );
        dumps.push((format!("the database {name}"), dump));
    }
    Ok(dumps)
}

/// The mock's tokens are nowhere but in the mock.
fn no_token(stack: &Stack, sheet: &mut Sheet, dumps: Vec<(String, String)>) -> Result<()> {
    sheet.say("== no token anywhere");
    let mut places = vec![
        (
            "the answers, the frames and the exports".to_string(),
            stack.seen.clone(),
        ),
        (
            "the requests of the coder's model".to_string(),
            fetch(&format!("{}/__admin/requests", stack.openai))?,
        ),
    ];
    for service in ["orchestrator", AGENT, "git-server"] {
        places.push((format!("the log of {service}"), stack.log(service)?));
    }
    places.extend(dumps);
    for (place, text) in places {
        // A place that could not be read holds no token either: that is no proof.
        sheet.check(
            !text.trim().is_empty() && !text.contains(SENTINEL),
            &format!("no token in {place}"),
            &if text.trim().is_empty() {
                format!("{place}: nothing was read")
            } else {
                format!("A TOKEN IS IN {place}")
            },
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    fn asked(events: &str) -> Asked {
        Asked {
            thread: "t".into(),
            state: "done".into(),
            export: format!(r#"{{"events":[{events}]}}"#),
        }
    }

    /// A step as the export has it: a start and an end, the label in both.
    fn step(id: &str, text: &str) -> String {
        let step = |more: &str| {
            format!(r#"{{"kind":"agent_step","data":{{"id":"{id}","label":"{CLONE}"{more}}}}}"#)
        };
        format!(
            "{},{}",
            step(""),
            step(&format!(r#","output":{{"text":"{text}"}}"#))
        )
    }

    #[test]
    fn the_steps_are_said_in_the_order_they_began_one_line_each() -> Result<()> {
        // `z` began first: the ids do not order them.
        let run = asked(&format!(
            r"{},{}",
            step("z", r"one\ntwo"),
            step("a", "three")
        ));
        assert_eq!(run.said(CLONE)?, ["one two", "three"]);
        assert!(run.said(PUSH)?.is_empty());
        Ok(())
    }

    #[test]
    fn only_the_right_refusal_and_end_pass() -> Result<()> {
        let refusal = "Not done: the person may not read this repository. tell the person.";
        for (events, why, ends, passes) in [
            (step("a", refusal), "may not read", "done", true),
            (step("a", refusal), "has not linked", "done", false),
            (step("a", refusal), "may not read", "blocked", false),
            (step("a", "Worktree ready."), "may not read", "done", false),
            (String::new(), "may not read", "done", false),
        ] {
            let mut sheet = Sheet::new();
            refused(&mut sheet, &asked(&events), CLONE, why, ends)?;
            let failed = sheet.lines.iter().any(|l| l.starts_with("FAIL"));
            assert_eq!(!failed, passes, "{why}, {ends}: {:?}", sheet.lines);
        }
        Ok(())
    }

    #[test]
    fn a_log_line_counts_for_its_address_and_repository_only() {
        let line =
            r#"git-server-1  | 172.18.0.1 - - [x] "GET /local/library.git/info/refs HTTP/1.1" 200"#;
        assert!(asks_about(line, "172.18.0.1", "local/library"));
        assert!(!asks_about(line, "172.18.0.16", "local/library"));
        assert!(!asks_about(line, "172.18.0", "local/library"));
        assert!(!asks_about(line, "172.18.0.1", "local/sandbox"));
        assert!(!asks_about(line, "", "local/library"));
    }

    #[test]
    fn a_stack_without_the_agent_is_a_setup_error() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path == "/token" {
                r#"{"access_token":"t"}"#
            } else {
                r#"[{"id":"chat"}]"#
            };
            (200, body.into())
        })?;
        let env = Env::of(&[
            ("BASE_URL", &base),
            ("OIDC_URL", &base),
            ("MOCK_GITHUB_PERSON_URL", &base),
            ("MOCK_OPENAI_URL", &base),
            ("GIT_SERVER_URL", &base),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        assert_eq!(run(&env, &mut Sheet::new())?, 2);
        Ok(())
    }
}
