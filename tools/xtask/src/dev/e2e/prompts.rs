//! A person's prompt library (ADR 0070, docs/api/prompts-v1.md): prompts with variables that are
//! questions of the UI catalog are saved, rendered on the server without sending anything, and shared
//! with roles under `prompts.share`. No agent is needed.
//!
//! The people are users of dev/mock-oidc/users.json that no other scenario signs in as, with the
//! roles of dev/orchestrator.yaml: the owner holds `prompts.share` (role `prompt-sharer`), the team
//! person holds `prompt-team`, which grants nothing and is what a prompt is shared with, the outsider
//! is a plain user, and the administrator reads no prompt that is not its own (ADR 0039). Every
//! prompt of the owner, the team person, the outsider and the MCP user is deleted before and after.
//!
//! What it checks: the config says the limit; a save, a list and a read; a render (the option's
//! label, nothing written) and its refused answers; the saves the rules refuse; revisions; sharing
//! with a role, with everybody and with nobody, and that the team person's answers never hold the
//! owner's e-mail; the permission `prompts.share`; the limit of 100; the same library over `/mcp`
//! with the dev token; delete; and that the orchestrator's log holds no word of a prompt (skipped,
//! and said so, where `docker compose` has no such service).
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `OWNER_EMAIL`, `TEAM_EMAIL`,
//! `OUTSIDER_EMAIL`, `ADMIN_EMAIL`, `MCP_USER_EMAIL`, `MCP_TOKEN` (the dummy token of
//! dev/mcp-tokens.yaml), `ORCH_SERVICE` (orchestrator), `RPC_TIMEOUT` (60).

use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::{Env, Sheet, Stop, finished, jq};

const REVIEW_TEXT: &str = "Review this PR for Security at depth 4.";

/// How long a plain `curl` of this scenario may take.
#[derive(Clone, Copy)]
struct Curl {
    mcp: u64,
    plain: u64,
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let curl = Curl { mcp: 60, plain: 30 };
    run_with(env, sheet, curl, Docker::of(vec!["docker".into()]))
}

fn run_with(env: &Env, sheet: &mut Sheet, curl: Curl, docker: Docker) -> Result<i32> {
    let stack = Stack::of(env, curl)?;
    let body = body(&stack, sheet, &docker);
    let code = finished(sheet, body, "prompts e2e");
    stack.purge()?;
    code
}

struct Stack {
    base: String,
    owner: Rpc,
    owner_header: String,
    owner_email: String,
    team: Rpc,
    outsider: Rpc,
    admin: Rpc,
    /// The person of the MCP token.
    dev: Rpc,
    mcp_token: String,
    service: String,
    curl: Curl,
}

impl Stack {
    fn of(env: &Env, curl: Curl) -> Result<Self> {
        let edge = format!("http://127.0.0.1:{}", env.or("EDGE_PORT", "8080"));
        let base = env.url("BASE_URL", &edge);
        let person = |variable: &str, default: &str| -> Result<(Rpc, String, String)> {
            let email = env.or(variable, default);
            let header = auth_header(env, &email)?;
            Ok((Rpc::new(env, &base, header.clone())?, header, email))
        };
        let (owner, owner_header, owner_email) = person("OWNER_EMAIL", "prompts@example.com")?;
        let team = person("TEAM_EMAIL", "prompts-team@example.com")?.0;
        let outsider = person("OUTSIDER_EMAIL", "prompts-outsider@example.com")?.0;
        let admin = person("ADMIN_EMAIL", "admin@example.com")?.0;
        let dev = person("MCP_USER_EMAIL", "dev@example.com")?.0;
        Ok(Self {
            base,
            owner,
            owner_header,
            owner_email,
            team,
            outsider,
            admin,
            dev,
            mcp_token: env.or("MCP_TOKEN", "dev-mcp-token-0123456789abcdef0123456789"),
            service: env.or("ORCH_SERVICE", "orchestrator"),
            curl,
        })
    }

    /// Deletes every prompt the four people own.
    fn purge(&self) -> Result<()> {
        for person in [&self.owner, &self.team, &self.outsider, &self.dev] {
            let list = person.call("listPrompts", &[Arg::Text("scope", "mine")])?;
            if list.status != "200" {
                continue;
            }
            let (_, ids) = jq(&["-r", ".items[].id"], &list.body)?;
            for id in ids.split_whitespace() {
                person.call("deletePrompt", &[Arg::Text("promptId", id)])?;
            }
        }
        Ok(())
    }
}

/// A value of an answer, or nothing when it is absent or null (`false` and `0` are values).
fn field(reply: &Reply, filter: &str) -> Result<String> {
    Ok(jq(
        &["-r", &format!("({filter}) | select(. != null)")],
        &reply.body,
    )?
    .1)
}

/// [`field`], where the script assigned it: an answer jq cannot read ends the scenario with jq's own
/// exit 5, as `set -e` did.
fn taken(reply: &Reply, filter: &str) -> Result<String> {
    let (ok, out) = jq(
        &["-r", &format!("({filter}) | select(. != null)")],
        &reply.body,
    )?;
    if ok { Ok(out) } else { Err(Stop(5).into()) }
}

/// `true` or `false`; anything else (absent, null, a string) is `not-a-boolean`.
fn bool_field(reply: &Reply, filter: &str) -> Result<String> {
    let program =
        format!(r#"({filter}) | if type == "boolean" then tostring else "not-a-boolean" end"#);
    Ok(jq(&["-r", &program], &reply.body)?.1)
}

/// `jq -r <program>` of the answer.
fn of(reply: &Reply, program: &str) -> Result<String> {
    Ok(jq(&["-r", program], &reply.body)?.1)
}

/// `jq -r --arg id <id> <program>` of the answer.
fn of_id(reply: &Reply, id: &str, program: &str) -> Result<String> {
    Ok(jq(&["-r", "--arg", "id", id, program], &reply.body)?.1)
}

/// `jq -n --arg name value ... <program>`.
fn built(args: &[(&str, &str)], program: &str) -> Result<String> {
    let mut all = vec!["-cn"];
    for (name, value) in args {
        all.extend(["--arg", name, value]);
    }
    all.push(program);
    Ok(jq(&all, "")?.1)
}

fn create(person: &Rpc, body: &str) -> Result<Reply> {
    person.call("createPrompt", &[Arg::Json("body", body)])
}

fn get(person: &Rpc, id: &str) -> Result<Reply> {
    person.call("getPrompt", &[Arg::Text("promptId", id)])
}

fn update(person: &Rpc, id: &str, body: &str) -> Result<Reply> {
    person.call(
        "updatePrompt",
        &[Arg::Text("promptId", id), Arg::Json("body", body)],
    )
}

fn render(person: &Rpc, id: &str, body: &str) -> Result<Reply> {
    person.call(
        "renderPrompt",
        &[Arg::Text("promptId", id), Arg::Json("body", body)],
    )
}

fn list(person: &Rpc, scope: &str) -> Result<Reply> {
    person.call("listPrompts", &[Arg::Text("scope", scope)])
}

/// What the parts hand to each other.
struct Review {
    run: String,
    name: String,
    id: String,
    first_revision: String,
    /// The one that renders for the team, and after the sharing.
    revision: String,
    answers: String,
}

fn body(stack: &Stack, sheet: &mut Sheet, docker: &Docker) -> Result<()> {
    // Letters only, so that no word of it is a word of anything else.
    let run = super::schedules::run_id()?;
    let name = format!("review-{run}");
    let sentinel = format!("zq{run}");

    sheet.say("== clean up");
    stack.purge()?;

    sheet.say("== config");
    let config = stack.owner.call("getConfig", &[])?;
    sheet.expect("getConfig is 200", &config.status, "200");
    sheet.expect(
        "it says prompts, with the limit",
        &field(&config, ".prompts.limit")?,
        "100",
    );

    let mut review = save(stack, sheet, run, name)?;
    render_checks(stack, sheet, &review)?;
    refusals(stack, sheet, &review)?;
    revisions_and_sharing(stack, sheet, &mut review)?;
    nobody_else(stack, sheet, &review)?;
    let everybody = the_permission(stack, sheet, &review)?;
    mcp(stack, sheet, &review, &sentinel)?;

    let withdraw = built(&[("rev", &everybody)], "{revision: $rev, audience: []}")?;
    let reply = update(&stack.owner, &review.id, &withdraw)?;
    sheet.expect("unsharing: 200", &reply.status, "200");
    let last = taken(&reply, ".revision")?;
    sheet.expect(
        "the team does not see it at once",
        &get(&stack.team, &review.id)?.status,
        "404",
    );
    sheet.expect(
        "nor does the outsider",
        &get(&stack.outsider, &review.id)?.status,
        "404",
    );

    the_limit(stack, sheet, &review)?;
    delete(stack, sheet, &review, &last)?;
    the_log(stack, sheet, docker, &review, &sentinel)
}

fn save(stack: &Stack, sheet: &mut Sheet, run: String, name: String) -> Result<Review> {
    sheet.say("== save");
    let body = built(
        &[("name", &name)],
        r#"{
  name: $name, title: "Review", description: "Review a pull request",
  body: "Review this PR for {{focus}} at depth {{depth}}.",
  variables: [
    {id: "focus", question: "Focus?", type: "select", options: [{value: "security", label: "Security"}, {value: "speed", label: "Speed"}]},
    {id: "depth", question: "Depth?", type: "scale", to: 5}
  ]}"#,
    )?;
    let owner = &stack.owner;
    // A success is 200 whatever the route answered (createPrompt was 201, deletePrompt 204).
    let reply = create(owner, &body)?;
    sheet.expect("create is 200 (201 on the route)", &reply.status, "200");
    let id = taken(&reply, ".id")?;
    let first_revision = taken(&reply, ".revision")?;
    let shaped = id.strip_prefix("p-").is_some_and(|rest| {
        rest.len() == 12
            && rest
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    });
    sheet.expect(
        "the id is p- and 12 characters",
        if shaped { "1" } else { "0" },
        "1",
    );
    sheet.expect("the caller owns it", &bool_field(&reply, ".own")?, "true");
    let mine = list(owner, "mine")?;
    sheet.expect("the list is 200", &mine.status, "200");
    sheet.expect(
        "the list has it as a summary with two variables",
        &of_id(&mine, &id, ".items[] | select(.id == $id) | .variableCount")?,
        "2",
    );
    sheet.expect(
        "a summary has no body",
        &of_id(
            &mine,
            &id,
            ".items[] | select(.id == $id) | (.body != null) or (.variables != null)",
        )?,
        "false",
    );
    sheet.expect(
        "the list says how many the caller holds",
        &field(&mine, ".held")?,
        "1",
    );
    let whole = get(owner, &id)?;
    sheet.expect("getPrompt is 200", &whole.status, "200");
    sheet.expect(
        "and has the body",
        &field(&whole, ".body")?,
        "Review this PR for {{focus}} at depth {{depth}}.",
    );
    sheet.expect(
        "and the two variables",
        &of(&whole, ".variables | length")?,
        "2",
    );
    Ok(Review {
        run,
        name,
        id,
        first_revision,
        revision: String::new(),
        answers: String::new(),
    })
}

const ANSWERS: &str = r#"{revision: $rev, answers: [{id: "focus", values: ["security"]}, {id: "depth", values: ["4"]}]}"#;

fn render_checks(stack: &Stack, sheet: &mut Sheet, review: &Review) -> Result<()> {
    sheet.say("== render");
    let (owner, id) = (&stack.owner, &review.id);
    let answers = built(&[("rev", &review.first_revision)], ANSWERS)?;
    let reply = render(owner, id, &answers)?;
    sheet.expect("render is 200", &reply.status, "200");
    sheet.expect(
        "it is the label, not the value",
        &field(&reply, ".text")?,
        REVIEW_TEXT,
    );
    sheet.expect(
        "and says the revision it used",
        &field(&reply, ".revision")?,
        &review.first_revision,
    );
    sheet.expect(
        "it wrote nothing: the revision is the same",
        &field(&get(owner, id)?, ".revision")?,
        &review.first_revision,
    );
    let reply = render(
        owner,
        id,
        r#"{"answers":[{"id":"focus","values":["security"]},{"id":"depth","values":["6"]}]}"#,
    )?;
    sheet.expect("a scale answer above the most is 422", &reply.status, "422");
    sheet.expect(
        "the problem is invalid_answer",
        &error_code(&reply.body)?,
        "invalid_answer",
    );
    sheet.expect(
        "for the question depth",
        &field(&reply, ".details.question")?,
        "depth",
    );
    sheet.expect(
        "by the rule above_max",
        &field(&reply, ".details.rule")?,
        "above_max",
    );
    let reply = render(
        owner,
        id,
        r#"{"answers":[{"id":"depth","values":["4"]},{"id":"focus","values":["security"]}]}"#,
    )?;
    sheet.expect("answers in the wrong order are 422", &reply.status, "422");
    let whole = format!(
        "{}/{}",
        field(&reply, ".details.rule")?,
        field(&reply, ".details.question")?
    );
    sheet.expect("unknown, for the whole answer", &whole, "unknown/*");
    let reply = render(
        owner,
        id,
        r#"{"answers":[{"id":"focus","values":["security"]},{"id":"depth","values":["4"]}],"note":"hi"}"#,
    )?;
    sheet.expect(
        "a note is refused: a prompt has no free box",
        &reply.status,
        "422",
    );
    sheet.expect("unexpected", &field(&reply, ".details.rule")?, "unexpected");
    Ok(())
}

fn refusals(stack: &Stack, sheet: &mut Sheet, review: &Review) -> Result<()> {
    sheet.say("== a save that the rules refuse");
    let owner = &stack.owner;
    let refuse = |sheet: &mut Sheet, what: &str, body: &str, status: &str, code: &str| {
        let reply = create(owner, body)?;
        sheet.expect(&format!("{what}: status"), &reply.status, status);
        sheet.expect(&format!("{what}: code"), &error_code(&reply.body)?, code);
        anyhow::Ok(reply)
    };
    refuse(
        sheet,
        "an undeclared variable",
        r#"{"name":"x","title":"T","body":"Hi {{who}}"}"#,
        "400",
        "undeclared_variable",
    )?;
    refuse(
        sheet,
        "a variable nothing uses",
        r#"{"name":"x","title":"T","body":"Hi","variables":[{"id":"who","question":"Who?","type":"text"}]}"#,
        "400",
        "unused_variable",
    )?;
    let spaced = refuse(
        sheet,
        "spaces in a reference",
        r#"{"name":"x","title":"T","body":"Hi {{ who }}"}"#,
        "400",
        "bad_reference",
    )?;
    sheet.expect(
        "and the offset is the one of the {{",
        &field(&spaced, ".details.offset")?,
        "3",
    );
    refuse(
        sheet,
        "an images question",
        r#"{"name":"x","title":"T","body":"{{p}}","variables":[{"id":"p","question":"P?","type":"images","options":[{"value":"a","label":"A"},{"value":"b","label":"B"}]}]}"#,
        "400",
        "bad_variable",
    )?;
    let again = built(
        &[("name", &review.name)],
        r#"{name: $name, title: "T", body: "x"}"#,
    )?;
    refuse(sheet, "the same name again", &again, "409", "name_taken")?;
    // A body that is not JSON cannot go through the helper, which builds the arguments with jq: it
    // is posted as it is.
    let out = Command::new("curl")
        .args(["-sS", "-o", "/dev/null", "-w", "%{http_code}"])
        .args(["--max-time", &stack.curl.plain.to_string(), "-X", "POST"])
        .arg(format!("{}/rpc/procedure.createPrompt", stack.base))
        .args(["-H", &stack.owner_header])
        .args(["-H", "content-type: application/json"])
        .args(["--data", "not json"])
        .stderr(Stdio::inherit())
        .output()
        .context("run curl")?;
    sheet.expect(
        "a body that is not JSON: status",
        &String::from_utf8_lossy(&out.stdout),
        "400",
    );
    Ok(())
}

fn revisions_and_sharing(stack: &Stack, sheet: &mut Sheet, review: &mut Review) -> Result<()> {
    sheet.say("== revisions");
    let (owner, team, id) = (&stack.owner, &stack.team, review.id.clone());
    let edit = built(
        &[("rev", &review.first_revision)],
        r#"{revision: $rev, title: "Review a change"}"#,
    )?;
    let reply = update(owner, &id, &edit)?;
    sheet.expect(
        "an edit that names the revision it read is 200",
        &reply.status,
        "200",
    );
    let second = taken(&reply, ".revision")?;
    sheet.expect(
        "and has a new revision",
        if second != review.first_revision {
            "yes"
        } else {
            "no"
        },
        "yes",
    );
    sheet.expect(
        "and the new title",
        &field(&reply, ".title")?,
        "Review a change",
    );
    let reply = update(owner, &id, &edit)?;
    sheet.expect(
        "the same edit with the old revision is 409",
        &reply.status,
        "409",
    );
    sheet.expect(
        "stale_revision",
        &error_code(&reply.body)?,
        "stale_revision",
    );

    sheet.say("== sharing");
    let share = built(
        &[("rev", &second)],
        r#"{revision: $rev, audience: ["prompt-team"]}"#,
    )?;
    let reply = update(owner, &id, &share)?;
    sheet.expect(
        "the owner shares with prompt-team: 200",
        &reply.status,
        "200",
    );
    review.revision = taken(&reply, ".revision")?;
    sheet.expect(
        "the owner sees the audience",
        &of(&reply, r#".audience | join(",")"#)?,
        "prompt-team",
    );
    // Every body the team person gets is kept, to be searched for the owner's e-mail.
    let mut theirs = String::new();
    let mut kept = |reply: Reply| {
        theirs.push_str(&reply.body);
        theirs.push('\n');
        reply
    };
    let shared = kept(list(team, "shared")?);
    sheet.expect("the team lists shared prompts: 200", &shared.status, "200");
    sheet.expect(
        "it is there",
        &of_id(&shared, &id, "[.items[] | select(.id == $id)] | length")?,
        "1",
    );
    sheet.expect(
        "as not their own",
        &of_id(&shared, &id, ".items[] | select(.id == $id) | .own")?,
        "false",
    );
    sheet.expect(
        "with no audience",
        &of_id(
            &shared,
            &id,
            ".items[] | select(.id == $id) | (.audience != null)",
        )?,
        "false",
    );
    let read = kept(get(team, &id)?);
    sheet.expect("the team reads it: 200", &read.status, "200");
    sheet.expect("not as theirs", &bool_field(&read, ".own")?, "false");
    sheet.expect(
        "with no audience",
        &of(&read, "(.audience != null)")?,
        "false",
    );
    review.answers = built(&[("rev", &review.revision)], ANSWERS)?;
    let rendered = kept(render(team, &id, &review.answers)?);
    sheet.expect("the team renders it: 200", &rendered.status, "200");
    sheet.expect("to the same text", &field(&rendered, ".text")?, REVIEW_TEXT);
    let mine_now = built(
        &[("rev", &review.revision)],
        r#"{revision: $rev, title: "Mine now"}"#,
    )?;
    let edited = kept(update(team, &id, &mine_now)?);
    sheet.expect("an edit by the team is 404", &edited.status, "404");
    let deleted = kept(team.call("deletePrompt", &[Arg::Text("promptId", &id)])?);
    sheet.expect("a delete by the team is 404", &deleted.status, "404");
    let found = theirs
        .lines()
        .filter(|l| l.contains(&stack.owner_email))
        .count();
    sheet.expect(
        "no answer the team got holds the owner's e-mail",
        &found.to_string(),
        "0",
    );
    Ok(())
}

fn nobody_else(stack: &Stack, sheet: &mut Sheet, review: &Review) -> Result<()> {
    sheet.say("== nobody else");
    let id = &review.id;
    for (who, person) in [("outsider", &stack.outsider), ("admin", &stack.admin)] {
        let shared = list(person, "shared")?;
        sheet.expect(
            &format!("{who}: the shared list is 200"),
            &shared.status,
            "200",
        );
        sheet.expect(
            &format!("{who}: it is not there"),
            &of_id(&shared, id, "[.items[] | select(.id == $id)] | length")?,
            "0",
        );
        sheet.expect(
            &format!("{who}: a read is 404"),
            &get(person, id)?.status,
            "404",
        );
        sheet.expect(
            &format!("{who}: a render is 404"),
            &render(person, id, &review.answers)?.status,
            "404",
        );
    }
    Ok(())
}

/// The permission `prompts.share`; the revision of the prompt once shared with everybody.
fn the_permission(stack: &Stack, sheet: &mut Sheet, review: &Review) -> Result<String> {
    sheet.say("== the permission");
    let (owner, outsider, id, run) = (&stack.owner, &stack.outsider, &review.id, &review.run);
    let reply = create(
        outsider,
        &format!(r#"{{"name":"mine-{run}","title":"Mine","body":"x"}}"#),
    )?;
    sheet.expect(
        "without prompts.share a private prompt is 200 (201 on the route)",
        &reply.status,
        "200",
    );
    let mine = taken(&reply, ".id")?;
    let mine_revision = taken(&reply, ".revision")?;
    let reply = create(
        outsider,
        &format!(r#"{{"name":"all-{run}","title":"All","body":"x","audience":["*"]}}"#),
    )?;
    sheet.expect("one shared with everybody is 403", &reply.status, "403");
    sheet.expect("forbidden", &error_code(&reply.body)?, "forbidden");
    let add = built(
        &[("rev", &mine_revision)],
        r#"{revision: $rev, audience: ["*"]}"#,
    )?;
    sheet.expect(
        "an edit that adds an audience is 403",
        &update(outsider, &mine, &add)?.status,
        "403",
    );
    // The owner shares it with everybody: the outsider lists it, then it is withdrawn.
    let everybody = built(
        &[("rev", &review.revision)],
        r#"{revision: $rev, audience: ["*"]}"#,
    )?;
    let reply = update(owner, id, &everybody)?;
    sheet.expect("the owner shares with everybody: 200", &reply.status, "200");
    let revision = taken(&reply, ".revision")?;
    let shared = list(outsider, "shared")?;
    sheet.expect("the outsider lists it", &shared.status, "200");
    sheet.expect(
        "it is there",
        &of_id(&shared, id, "[.items[] | select(.id == $id)] | length")?,
        "1",
    );
    Ok(revision)
}

/// One JSON-RPC POST to `/mcp`: whether curl left with 0, the status and the raw answer.
fn mcp_post(stack: &Stack, token: &str, body: &str) -> Result<(bool, String, String)> {
    let dir = crate::util::TempDir::new("mcp")?;
    let answer = dir.path().join("answer");
    let out = Command::new("curl")
        .args(["-sS", "--max-time", &stack.curl.mcp.to_string(), "-o"])
        .arg(&answer)
        .args(["-w", "%{http_code}", "-X", "POST"])
        .arg(format!("{}/mcp", stack.base))
        .args(["-H", "Content-Type: application/json"])
        .args(["-H", "Accept: application/json, text/event-stream"])
        .args(["-H", &format!("Authorization: Bearer {token}")])
        .args(["-d", body])
        .stderr(Stdio::inherit())
        .output()
        .context("run curl")?;
    let raw = std::fs::read(&answer).unwrap_or_default();
    Ok((
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&raw).into_owned(),
    ))
}

/// The requests to `/mcp`, and the message that answered the last one.
struct Mcp<'a> {
    stack: &'a Stack,
    message: String,
}

impl Mcp<'_> {
    /// The status, empty when curl or jq failed; the message of the answer (JSON or a server-sent
    /// event) is kept. Every request has the id 1, as the script's (it counted in a subshell).
    fn call(&mut self, method: &str, params: &str) -> Result<String> {
        let body = jq(
            &[
                "-cn",
                "--argjson",
                "id",
                "1",
                "--arg",
                "m",
                method,
                "--argjson",
                "p",
                params,
                r#"{jsonrpc: "2.0", id: $id, method: $m, params: $p}"#,
            ],
            "",
        )?
        .1;
        let (ok, status, raw) = mcp_post(self.stack, &self.stack.mcp_token, &body)?;
        if !ok {
            return Ok(String::new());
        }
        let messages = if raw.starts_with('{') {
            raw
        } else {
            raw.lines()
                .filter_map(|l| l.strip_prefix("data:"))
                .map(|l| format!("{}\n", l.trim_start_matches(' ')))
                .collect()
        };
        let (ok, message) = jq(
            &["-c", "--argjson", "id", "1", "select(.id == $id)"],
            &messages,
        )?;
        self.message = message;
        Ok(if ok { status } else { String::new() })
    }

    fn field(&self, filter: &str) -> Result<String> {
        Ok(jq(
            &["-r", &format!("({filter}) | select(. != null)")],
            &self.message,
        )?
        .1)
    }

    /// How many lines of the error's message say `words`.
    fn errors_saying(&self, words: &str) -> Result<String> {
        let message = self.field(".error.message // empty")?;
        Ok(message
            .lines()
            .filter(|l| l.contains(words))
            .count()
            .to_string())
    }
}

/// The same library over the orchestrator's MCP server (/mcp): the bearer token of
/// dev/mcp-tokens.yaml is the person `dev@example.com`, who holds neither `prompts.share` nor the
/// role `prompt-team`. The prompt is shared with everybody here, so that person sees it; the owner's
/// private prompt and the one shared with `prompt-team` are not theirs to see.
fn mcp(stack: &Stack, sheet: &mut Sheet, review: &Review, sentinel: &str) -> Result<()> {
    sheet.say("== mcp");
    let (owner, dev) = (&stack.owner, &stack.dev);
    let (name, run) = (&review.name, &review.run);
    let private = create(
        owner,
        &format!(r#"{{"name":"private-{run}","title":"Private","body":"private{sentinel}"}}"#),
    )?;
    let private = taken(&private, ".id")?;
    create(
        owner,
        &format!(
            r#"{{"name":"team-{run}","title":"Team","body":"team{sentinel}","audience":["prompt-team"]}}"#
        ),
    )?;
    create(
        dev,
        &format!(r#"{{"name":"devown-{run}","title":"Dev own","body":"devown{sentinel}"}}"#),
    )?;
    let mut mcp = Mcp {
        stack,
        message: String::new(),
    };
    let status = mcp.call(
        "initialize",
        r#"{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"prompts-e2e.sh","version":"0"}}"#,
    )?;
    sheet.expect("initialize is 200", &status, "200");
    sheet.expect(
        "the server offers prompts",
        &mcp.field(".result.capabilities.prompts | type")?,
        "object",
    );
    sheet.expect(
        "prompts/list is 200",
        &mcp.call("prompts/list", "{}")?,
        "200",
    );
    let listed = mcp.message.clone();
    let count = |program: &str, args: &[(&str, &str)]| -> Result<String> {
        let mut all = vec!["-r"];
        for (name, value) in args {
            all.extend(["--arg", name, value]);
        }
        all.push(program);
        Ok(jq(&all, &listed)?.1)
    };
    let named = "[.result.prompts[] | select(.name == $n)] | length";
    sheet.expect(
        "the shared prompt is listed under its name",
        &count(named, &[("n", name)])?,
        "1",
    );
    sheet.expect(
        "with its two variables as arguments",
        &count(
            r#".result.prompts[] | select(.name == $n) | [.arguments[].name] | join(",")"#,
            &[("n", name)],
        )?,
        "focus,depth",
    );
    sheet.expect(
        "the person's own prompt is listed",
        &count(named, &[("n", &format!("devown-{run}"))])?,
        "1",
    );
    sheet.expect(
        "the owner's private prompt is NOT listed",
        &count(
            "[.result.prompts[] | select(.name == $n or .name == $i)] | length",
            &[("n", &format!("private-{run}")), ("i", &private)],
        )?,
        "0",
    );
    sheet.expect(
        "the prompt shared with prompt-team is NOT listed",
        &count(named, &[("n", &format!("team-{run}"))])?,
        "0",
    );
    // What the API lists for the same person: the two lists name the same prompts.
    let all = list(dev, "all")?;
    sheet.expect(
        "the list is the one of listPrompts?scope=all",
        &of(&all, r#"[.items[].name] | sort | join(",")"#)?,
        &count(r#"[.result.prompts[].name] | sort | join(",")"#, &[])?,
    );
    mcp_get(stack, sheet, review, &mut mcp, &private)?;
    let (_, status, _) = mcp_post(
        stack,
        "",
        r#"{"jsonrpc":"2.0","id":99,"method":"prompts/list"}"#,
    )?;
    sheet.expect("no token, no prompts: 401", &status, "401");
    Ok(())
}

fn mcp_get(
    stack: &Stack,
    sheet: &mut Sheet,
    review: &Review,
    mcp: &mut Mcp,
    private: &str,
) -> Result<()> {
    let (dev, id, name, run) = (&stack.dev, &review.id, &review.name, &review.run);
    let params = |name: &str, arguments: &str| -> Result<String> {
        let program = if arguments.is_empty() {
            "{name: $n}".to_string()
        } else {
            format!("{{name: $n, arguments: {arguments}}}")
        };
        built(&[("n", name)], &program)
    };
    let asked = params(name, r#"{focus: "security", depth: "4"}"#)?;
    sheet.expect(
        "prompts/get is 200",
        &mcp.call("prompts/get", &asked)?,
        "200",
    );
    sheet.expect(
        "one message, role user",
        &mcp.field(r#".result.messages | map(.role) | join(",")"#)?,
        "user",
    );
    let text = mcp.field(".result.messages[0].content.text")?;
    let revision = taken(&get(dev, id)?, ".revision")?;
    let body = format!(
        r#"{{"revision":"{revision}","answers":[{{"id":"focus","values":["security"]}},{{"id":"depth","values":["4"]}}]}}"#
    );
    let rendered = render(dev, id, &body)?;
    sheet.expect(
        "its text is what renderPrompt answers",
        &text,
        &field(&rendered, ".text")?,
    );
    sheet.expect("and the label, not the value", &text, REVIEW_TEXT);
    let asked = params(&format!("private-{run}"), "")?;
    sheet.expect(
        "the owner's private prompt is an unknown prompt for prompts/get",
        &mcp.call("prompts/get", &asked)?,
        "200",
    );
    sheet.expect(
        "with a protocol error",
        &mcp.errors_saying("unknown prompt")?,
        "1",
    );
    mcp.call("prompts/get", &params(private, "")?)?;
    sheet.expect(
        "the same answer for the id of the private prompt",
        &mcp.errors_saying("unknown prompt")?,
        "1",
    );
    mcp.call(
        "prompts/get",
        &params(name, r#"{focus: "security", depth: "6"}"#)?,
    )?;
    sheet.expect(
        "an answer the rules refuse is a protocol error",
        &mcp.errors_saying("depth")?,
        "1",
    );
    Ok(())
}

fn the_limit(stack: &Stack, sheet: &mut Sheet, review: &Review) -> Result<()> {
    sheet.say("== the limit");
    let (outsider, run) = (&stack.outsider, &review.run);
    let held = |reply: &Reply| taken(reply, ".held");
    let before = held(&list(outsider, "mine")?)?;
    // The script's arithmetic: nothing is 0, and what is not a number ended it with 2.
    let before = if before.is_empty() { "0" } else { &before };
    let Ok(before) = before.parse::<i64>() else {
        return Err(Stop(2).into());
    };
    for i in 0..100 - before {
        create(
            outsider,
            &format!(r#"{{"name":"fill-{run}-{i}","title":"Fill","body":"x"}}"#),
        )?;
    }
    sheet.expect(
        "the person holds 100",
        &field(&list(outsider, "mine")?, ".held")?,
        "100",
    );
    let reply = create(
        outsider,
        &format!(r#"{{"name":"one-more-{run}","title":"One","body":"x"}}"#),
    )?;
    sheet.expect("the 101st is 409", &reply.status, "409");
    sheet.expect(
        "too_many_prompts",
        &error_code(&reply.body)?,
        "too_many_prompts",
    );
    sheet.expect(
        "and the list still says 100",
        &field(&list(outsider, "mine")?, ".held")?,
        "100",
    );
    Ok(())
}

fn delete(stack: &Stack, sheet: &mut Sheet, review: &Review, last: &str) -> Result<()> {
    sheet.say("== delete");
    let (owner, id) = (&stack.owner, &review.id);
    let with = |revision: &str| {
        owner.call(
            "deletePrompt",
            &[Arg::Text("promptId", id), Arg::Text("revision", revision)],
        )
    };
    let reply = with(&review.first_revision)?;
    sheet.expect(
        "a delete with a stale revision is 409",
        &reply.status,
        "409",
    );
    sheet.expect(
        "stale_revision",
        &error_code(&reply.body)?,
        "stale_revision",
    );
    sheet.expect(
        "a delete with the current revision is 200 (204 on the route)",
        &with(last)?.status,
        "200",
    );
    sheet.expect(
        "the second is 404",
        &owner.status("deletePrompt", &[Arg::Text("promptId", id)])?,
        "404",
    );
    sheet.expect("a read is 404", &get(owner, id)?.status, "404");
    Ok(())
}

fn the_log(
    stack: &Stack,
    sheet: &mut Sheet,
    docker: &Docker,
    review: &Review,
    sentinel: &str,
) -> Result<()> {
    sheet.say("== the log");
    // A prompt whose every word is made up for this run: the log must hold none of it.
    let prompt = built(
        &[("s", sentinel)],
        r#"{
  name: ("log-" + $s), title: ("title" + $s), description: ("description" + $s),
  body: ("body" + $s + " {{x}}"),
  variables: [{id: "x", question: "X?", type: "text"}],
  audience: [("role" + $s)]
}"#,
    )?;
    let owner = &stack.owner;
    let reply = create(owner, &prompt)?;
    sheet.expect(
        "a prompt of made-up words is 200 (201 on the route)",
        &reply.status,
        "200",
    );
    let id = taken(&reply, ".id")?;
    let answer = format!(r#"{{"answers":[{{"id":"x","values":[],"text":"answer{sentinel}"}}]}}"#);
    sheet.expect(
        "its render is 200",
        &render(owner, &id, &answer)?.status,
        "200",
    );
    owner.call("deletePrompt", &[Arg::Text("promptId", &id)])?;
    docker.log_holds_none(
        sheet,
        &stack.service,
        &[sentinel, &review.run, "Review this PR"],
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let curl = Curl { mcp: 1, plain: 1 };
        run_with(&env, sheet, curl, Docker::of(vec!["false".into()]))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, r#"{"held":100,"items":[]}"#.into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        assert!(
            sheet
                .lines
                .iter()
                .any(|l| l == "FAIL it says prompts, with the limit: expected '100', got ''"),
            "{:?}",
            sheet.lines
        );
        assert_eq!(
            sheet.lines.last().map(String::as_str),
            Some("prompts e2e FAILED")
        );
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        // The whole scenario would make a call at the time limit for each of the hundred prompts
        // of the limit, so its first parts and its own curls are run.
        let base = silent()?;
        let env = Env::of(&[
            ("BASE_URL", &base),
            ("AUTH_BEARER", "t"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let stack = Stack::of(&env, Curl { mcp: 1, plain: 1 })?;
        let mut sheet = Sheet::new();
        let started = Instant::now();
        let review = save(&stack, &mut sheet, "abc".into(), "review-abc".into())?;
        refusals(&stack, &mut sheet, &review)?;
        let (answered, status, _) = mcp_post(&stack, &stack.mcp_token, "{}")?;
        assert_eq!((answered, status.as_str()), (false, "000"));
        assert!(sheet.failed);
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "{:?}",
            started.elapsed()
        );
        Ok(())
    }
}
