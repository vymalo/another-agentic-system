//! A person's own agent on the message path (ANR-806, part 2): a person's first message to the coder
//! makes their agent on the platform, a message to a suspended agent resumes it, both wait until the
//! agent is ready before the message is written and sent, and a wait that runs out ends at the
//! configured bound with a refusal and writes nothing.
//!
//! `cargo xtask dev e2e provisioner` needs the stack WITH its override (the platform is
//! `mock-platform`, a WireMock; the orchestrator has a `provisioner` section):
//!
//! ```sh
//! docker compose -f compose.yaml -f dev/compose.provisioner.yaml --profile app up -d --build --wait
//! ```
//!
//! The platform's owner routes are `/v1/owners/{owner}/agents/{name}` (another-agentic-platform's
//! Platform API). The owner of a person is 24 hex digits of the SHA-256 of their user id
//! (`Provisioning::owner_of` in crates/app/src/provisioning.rs) and the agent is `coder-<owner>`. In
//! this stack the user id is the `sub` of the person's token, which is also the `account` the agent is
//! charged to (ADR 0108, ANR-1321): it is read from the token that is sent. The scenario gives
//! `mock-platform` one state machine per person through its admin API, then asks the orchestrator
//! through the edge (a run of `adam`, the coder, whose alias `coder` the kind is read from):
//!
//! * dev@example.com: absent, made by the first message (`PUT If-None-Match: *`), ready a poll later;
//! * holder@example.com: suspended, resumed by `PUT If-Match: <etag>` with `suspend: false`, ready a
//!   poll later; the machines are reset and a second message to the same thread resumes it again;
//! * admin@example.com: never ready.
//!
//! Since ANR-1061 the message is SENT to the person's own agent, not to the deployment's `adam`: the
//! scenario lists `coder-<owner>` of dev and of the holder in `mock-registry`, both at
//! `mock-own-agent`, a WireMock A2A agent with a journal of its own.
//!
//! The checks:
//! * (a) a first message makes the agent: one create, whose body names the agent, the owner, the
//!   account, `suspend: false` and the deployment's form of the coder, with a bearer token; it polled
//!   until ready; the thread ends `blocked` or `done`; its first event is not before the platform's
//!   first `ready` answer; the message is in the own agent's journal and the thread holds that agent's
//!   answer (`Data: ...`, which `adam` never says); and a message to `chat`, which is not provisioned,
//!   makes no request to the platform;
//! * (b) a suspended agent is resumed, once for each of two messages, and is not made a second time;
//! * (c) the wait ends at the bound: refused after at least 5 s and at most 16 s (the bound, 6 s, and
//!   its backstop), `agent_not_ready`, "not ready after 6s"; the platform saw the create and several
//!   polls; no thread was written.
//!
//! It RESETS the stubs and the journal of `mock-platform` first, so run it on a stack you are not in
//! the middle of another scenario on. However it ends, a process of its own then puts back the stubs
//! of the registry and the journal of the own agent. Two threads stay behind. Variables (defaults match
//! compose.yaml and dev/compose.provisioner.yaml on one machine): `BASE_URL`, `EDGE_PORT` (8080),
//! `MOCK_PLATFORM_URL`, `MOCK_PLATFORM_PORT` (8105), `MOCK_REGISTRY_URL`, `MOCK_REGISTRY_PORT` (8084),
//! `MOCK_OWN_AGENT_URL`, `MOCK_OWN_AGENT_PORT` (8106), `AGENT_ID` (adam), `READY_TIMEOUT` (6, the
//! `readyTimeoutSecs` of dev/orchestrator.provisioner.yaml), `TIMEOUT` (120, the seconds to wait for a
//! thread to stop), `RPC_TIMEOUT` (60).

use std::time::{Duration, Instant};

use anyhow::{Result, bail};

use super::delete::sha256;
use super::registry::listing;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, error_detail};
use super::scene::{curl, edge, give_up, holds, made, mock, show, verdict};
use super::tidy::{Watch, watched};
use super::{Env, Sheet, head, jq, jq_or, jqr, require_tools, run_message, uuid, wait_state};

const CARD: &str = "http://mock-own-agent:8080/.well-known/agent-card.json";
const JSON: &str = "content-type: application/json";
const NOT_THERE: &str = "If-None-Match: *";
const THE_TAG: &str = r#"If-Match: "s1""#;

/// The admin API of a WireMock.
struct Mock(String);

impl Mock {
    /// Whether it answered, and what.
    fn ask(&self, method: &str, path: &str, body: Option<&str>) -> Result<(bool, String)> {
        let url = format!("{}/__admin{path}", self.0);
        let mut args = vec!["-fsS", "--max-time", "30", "-X", method, &url];
        if let Some(body) = body {
            args.extend(["-H", JSON, "-d", body]);
        }
        let (ok, answer, _) = curl(&args)?;
        Ok((ok, answer))
    }

    /// The same, where a mock that does not answer ends the scenario.
    fn must(&self, method: &str, path: &str, body: Option<&str>) -> Result<String> {
        let (ok, answer) = self.ask(method, path, body)?;
        if !ok {
            bail!("{method} {}/__admin{path} failed", self.0);
        }
        Ok(answer)
    }

    /// How many requests it saw, with the header line `header` when one is given.
    fn count(&self, method: &str, path: &str, header: &str) -> Result<String> {
        let (name, value) = header.split_once(": ").unwrap_or_default();
        let request = made(
            &[
                Arg::Text("m", method),
                Arg::Text("p", path),
                Arg::Text("hn", name),
                Arg::Text("hv", value),
            ],
            "{method: $m, urlPath: $p} + (if $hn == \"\" then {} else {headers: {($hn): {equalTo: $hv}}} end)",
        )?;
        let answer = self.must("POST", "/requests/count", Some(&request))?;
        jqr(".count", &answer)
    }

    /// The requests, oldest first.
    fn requests(&self, method: &str, path: &str) -> Result<String> {
        let request = made(
            &[Arg::Text("m", method), Arg::Text("p", path)],
            "{method: $m, urlPath: $p}",
        )?;
        let answer = self.must("POST", "/requests/find", Some(&request))?;
        Ok(jq(&["-c", ".requests | sort_by(.loggedDate)"], &answer)?.1)
    }

    /// The state of a person's machine.
    fn state(&self, person: &str) -> Result<String> {
        show(
            &self.must("GET", "/scenarios", None)?,
            &[Arg::Text("name", person)],
            ".scenarios[] | select(.name == $name) | .state",
        )
    }
}

struct Person {
    rpc: Rpc,
    sub: String,
    owner: String,
    /// The agent's resource at the platform.
    path: String,
}

impl Person {
    fn of(env: &Env, email: &str) -> Result<Self> {
        let auth = auth_header(env, email)?;
        let sub = sub_of(&auth)?;
        // The owner key, as the orchestrator derives it from the user id.
        let owner = head(&sha256(sub.as_bytes())?, 24);
        Ok(Self {
            rpc: Rpc::new(env, &edge(env), auth)?,
            path: format!("/v1/owners/{owner}/agents/coder-{owner}"),
            sub,
            owner,
        })
    }
}

/// The `sub` of the token in a header line `Authorization: Bearer <JWT>`, empty when it has none.
fn sub_of(header: &str) -> Result<String> {
    let payload = header.split('.').nth(1).unwrap_or_default();
    let mut payload = payload.replace('_', "/").replace('-', "+");
    while !payload.len().is_multiple_of(4) {
        payload.push('=');
    }
    show(
        "null",
        &[Arg::Text("payload", &payload)],
        "$payload | @base64d | fromjson | .sub // empty",
    )
}

struct Scene<'a> {
    sheet: &'a mut Sheet,
    platform: Mock,
    registry: Mock,
    own: Mock,
    dev: Person,
    holder: Person,
    admin: Person,
    agent: String,
    ready_timeout: u64,
    timeout: u64,
}

fn mocks(env: &Env) -> [Mock; 3] {
    [
        Mock(mock(env, "MOCK_PLATFORM_URL", "MOCK_PLATFORM_PORT", "8105")),
        Mock(mock(env, "MOCK_REGISTRY_URL", "MOCK_REGISTRY_PORT", "8084")),
        Mock(mock(
            env,
            "MOCK_OWN_AGENT_URL",
            "MOCK_OWN_AGENT_PORT",
            "8106",
        )),
    ]
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, watched)
}

fn run_with(env: &Env, sheet: &mut Sheet, watch: Watch) -> Result<i32> {
    let body = body(env, sheet, watch);
    verdict(sheet, body, "provisioner e2e")
}

/// The stubs of the registry and the journal of the own agent are put back, once the scenario has
/// ended. A mock that is gone has none.
pub(super) fn tidy(env: &Env) -> Result<()> {
    let [_, registry, own] = mocks(env);
    registry.ask("POST", "/mappings/reset", None)?;
    own.ask("DELETE", "/requests", None)?;
    Ok(())
}

fn body(env: &Env, sheet: &mut Sheet, watch: Watch) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let [platform, registry, own] = mocks(env);
    let mut scene = Scene {
        platform,
        registry,
        own,
        dev: Person::of(env, "dev@example.com")?,
        holder: Person::of(env, "holder@example.com")?,
        admin: Person::of(env, "admin@example.com")?,
        agent: env.or("AGENT_ID", "adam"),
        ready_timeout: env.seconds("READY_TIMEOUT", 6)?,
        timeout: env.seconds("TIMEOUT", 120)?,
        sheet,
    };
    let _tidied = watch(&["provisioner"])?;
    scene.the_platform()?;
    scene.a_first_message()?;
    scene.a_suspended_agent()?;
    scene.the_bound()?;
    scene.platform.must("POST", "/mappings/reset", None)?;
    scene.platform.must("DELETE", "/requests", None)?;
    Ok(())
}

/// One mapping of a person's state machine.
struct Stub<'a> {
    from: &'a str,
    /// Empty to stay in `from`.
    to: &'a str,
    method: &'a str,
    /// The header line the request must have.
    header: &'a str,
    status: &'a str,
    /// The state of the agent that is answered; empty is a 404 problem.
    state: &'a str,
    etag: &'a str,
}

fn mapping(person: &str, path: &str, stub: &Stub) -> Result<String> {
    let (name, value) = stub.header.split_once(": ").unwrap_or_default();
    made(
        &[
            Arg::Text("scenario", person),
            Arg::Text("from", stub.from),
            Arg::Text("to", stub.to),
            Arg::Text("method", stub.method),
            Arg::Text("path", path),
            Arg::Json("status", stub.status),
            Arg::Text("state", stub.state),
            Arg::Text("etag", stub.etag),
            Arg::Text("hname", name),
            Arg::Text("hvalue", value),
        ],
        r#"(if $state == "" then {type: "urn:vymalo:agents:problem:not-found", status: 404} else {state: $state} end | tojson) as $body |
    {scenarioName: $scenario, requiredScenarioState: $from,
     request: ({method: $method, urlPath: $path} + (if $hname == "" then {} else {headers: {($hname): {equalTo: $hvalue}}} end)),
     response: {status: $status, body: $body,
                headers: ({"Content-Type": (if $status == 404 then "application/problem+json" else "application/json" end)}
                          + (if $etag == "" then {} else {ETag: $etag} end))}}
    + (if $to == "" then {} else {newScenarioState: $to} end)"#,
    )
}

const fn stub<'a>(moves: [&'a str; 2], request: [&'a str; 2], answer: [&'a str; 3]) -> Stub<'a> {
    Stub {
        from: moves[0],
        to: moves[1],
        method: request[0],
        header: request[1],
        status: answer[0],
        state: answer[1],
        etag: answer[2],
    }
}

/// Absent, made by the first message, saving, ready one poll later.
const DEV: [Stub; 4] = [
    stub(
        ["Started", "Saving"],
        ["PUT", NOT_THERE],
        ["201", "saving", r#""d1""#],
    ),
    stub(["Started", ""], ["GET", ""], ["404", "", ""]),
    stub(
        ["Saving", "Ready"],
        ["GET", ""],
        ["200", "saving", r#""d2""#],
    ),
    stub(["Ready", ""], ["GET", ""], ["200", "ready", r#""d3""#]),
];
/// Suspended, resumed by `PUT If-Match`, saving, ready one poll later.
const HOLDER: [Stub; 4] = [
    stub(
        ["Started", "Saving"],
        ["PUT", THE_TAG],
        ["200", "saving", r#""s2""#],
    ),
    stub(
        ["Started", ""],
        ["GET", ""],
        ["200", "suspended", r#""s1""#],
    ),
    stub(
        ["Saving", "Ready"],
        ["GET", ""],
        ["200", "saving", r#""s3""#],
    ),
    stub(["Ready", ""], ["GET", ""], ["200", "ready", r#""s4""#]),
];
/// Made, then saving for ever.
const ADMIN: [Stub; 3] = [
    stub(
        ["Started", "Stuck"],
        ["PUT", NOT_THERE],
        ["201", "saving", r#""a1""#],
    ),
    stub(["Started", ""], ["GET", ""], ["404", "", ""]),
    stub(["Stuck", ""], ["GET", ""], ["200", "saving", r#""a2""#]),
];

/// An event's time in milliseconds, which its fraction carries.
const FIRST_EVENT_MS: &str = r#".events[0].at // empty | capture("^(?<s>[^.Z]+)(\\.(?<f>[0-9]+))?Z$")
  | (((.s + "Z") | fromdateiso8601) * 1000 + (((.f // "") + "000")[0:3] | tonumber))"#;
const OWN_ANSWER: &str =
    r#"[.events[] | tostring | select(contains("Data: nine seasons"))] | length >= 1"#;

/// `?` for what could not be read.
fn known(value: &str) -> &str {
    if value.is_empty() { "?" } else { value }
}

fn number(count: &str) -> u64 {
    count.parse().unwrap_or(0)
}

impl Scene<'_> {
    /// The machines of the three people, and the registry's list of the own agents.
    fn the_platform(&mut self) -> Result<()> {
        let at = self.platform.0.clone();
        if !self.platform.ask("GET", "/health", None)?.0 {
            return give_up(
                self.sheet,
                &format!(
                    "mock-platform does not answer at {at} (the stack of dev/compose.provisioner.yaml?)"
                ),
            );
        }
        self.sheet.ok(&format!("mock-platform answers at {at}"));
        self.platform.must("POST", "/mappings/reset", None)?;
        self.platform.must("DELETE", "/requests", None)?;
        self.platform.must("POST", "/scenarios/reset", None)?;
        let subs = [&self.dev.sub, &self.holder.sub, &self.admin.sub];
        if subs.iter().any(|sub| sub.is_empty()) {
            let what = format!(
                "a token has no sub: dev '{}', holder '{}', admin '{}'",
                subs[0], subs[1], subs[2]
            );
            return give_up(self.sheet, &what);
        }
        self.sheet.ok("each token has a sub");
        for (name, person, stubs) in [
            ("dev", &self.dev, &DEV[..]),
            ("holder", &self.holder, &HOLDER[..]),
            ("admin", &self.admin, &ADMIN[..]),
        ] {
            for stub in stubs {
                let mapping = mapping(name, &person.path, stub)?;
                self.platform.must("POST", "/mappings", Some(&mapping))?;
            }
        }
        let own = self.own.0.clone();
        if !self.own.ask("GET", "/health", None)?.0 {
            return give_up(
                self.sheet,
                &format!("mock-own-agent does not answer at {own}"),
            );
        }
        self.sheet.ok(&format!("mock-own-agent answers at {own}"));
        self.own.must("DELETE", "/requests", None)?;
        let items = made(
            &[
                Arg::Text("card", CARD),
                Arg::Text("d", &format!("coder-{}", self.dev.owner)),
                Arg::Text("h", &format!("coder-{}", self.holder.owner)),
            ],
            r#"[
  {href: $card, type: "application/json", title: "Dev coder", service: [$d], tags: ["coding"], audience: ["*"]},
  {href: $card, type: "application/json", title: "Holder coder", service: [$h], tags: ["coding"], audience: ["*"]}]"#,
        )?;
        // Priority 0 wins over the two stubs of the file.
        let stub = made(
            &[Arg::Json("response", &listing(&items)?)],
            r#"{name: "the platform lists the agents of dev and the holder", priority: 0,
    request: {method: "GET", urlPath: "/registry/v1/agents"}, response: $response}"#,
        )?;
        self.registry.must("POST", "/mappings", Some(&stub))?;
        let mappings = self.platform.must("GET", "/mappings", None)?;
        self.sheet.ok(&format!(
            "stubs for three people: {} mappings",
            jqr(".mappings | length", &mappings)?
        ));
        Ok(())
    }

    fn message(
        &self,
        person: &Person,
        agent: &str,
        thread: &str,
        text: &str,
    ) -> Result<(String, Reply)> {
        run_message(&person.rpc, agent, thread, text, "{}", self.timeout)
    }

    fn settled(&self, person: &Person, thread: &str) -> Result<String> {
        wait_state(&person.rpc, thread, Duration::from_secs(2), self.timeout)
    }

    /// How many messages the person's own agent was sent that hold `marker`.
    fn in_own_agent(&self, marker: &str) -> Result<u64> {
        let found = self.own.requests("POST", "/a2a")?;
        let count = show(
            &found,
            &[Arg::Text("m", marker)],
            r#"[.[] | .body // "" | select(contains($m))] | length"#,
        )?;
        Ok(number(&count))
    }

    /// The run was accepted, or the scenario ends.
    fn accepted(&mut self, who: &str, (code, reply): (String, Reply)) -> Result<()> {
        if code == "200" {
            self.sheet.ok("the run was accepted (HTTP 200)");
            return Ok(());
        }
        let what = format!(
            "runAgent {}{who} answered HTTP {code}: {} {}",
            self.agent,
            head(&reply.error, 300),
            head(&reply.body, 300)
        );
        give_up(self.sheet, &what)
    }

    fn ended(&mut self, state: &str, ok: &str) {
        self.sheet.check(
            ["blocked", "done"].contains(&state),
            &format!("the thread ended {state}{ok}"),
            &format!("the thread ended '{state}', want blocked or done"),
        );
    }

    fn a_first_message(&mut self) -> Result<()> {
        let thread = uuid()?;
        self.sheet
            .say(format!("(a) dev's first message, thread {thread}"));
        let marker = format!("own-agent-marker-a-{}", uuid()?);
        let run = self.message(&self.dev, &self.agent, &thread, &format!("hi {marker}"))?;
        self.accepted("", run)?;
        let state = self.settled(&self.dev, &thread)?;
        self.ended(&state, " (the coder answered once the agent was ready)");
        self.the_create()?;
        self.the_order(&thread, &marker)?;

        // An agent that is not provisioned is not asked for.
        let total = |scene: &Self| -> Result<u64> {
            let all = scene.platform.must("GET", "/requests", None)?;
            Ok(number(&jqr(".requests | length", &all)?))
        };
        let before = total(self)?;
        let chat = uuid()?;
        let (code, _) = self.message(&self.dev, "chat", &chat, "hi")?;
        self.settled(&self.dev, &chat)?;
        let after = total(self)?;
        self.sheet.check(
            code == "200" && before == after,
            "a message to chat made no request to the platform",
            &format!(
                "a message to chat: HTTP {code}, the platform saw {} request(s), want none",
                after.saturating_sub(before)
            ),
        );
        Ok(())
    }

    /// The one create of dev's agent.
    fn the_create(&mut self) -> Result<()> {
        let dev = &self.dev;
        let creates = self.platform.count("PUT", &dev.path, NOT_THERE)?;
        self.sheet.check(
            creates == "1",
            "the platform saw one PUT If-None-Match: * for coder-<owner>",
            &format!(
                "the platform saw {creates} conditional creates for {}, want 1",
                dev.path
            ),
        );
        let puts = self.platform.requests("PUT", &dev.path)?;
        let form = holds(
            &puts,
            &[
                Arg::Text("owner", &dev.owner),
                Arg::Text("name", &format!("coder-{}", dev.owner)),
                Arg::Text("account", &dev.sub),
            ],
            r#".[0].body | fromjson | (.name == $name and .owner == $owner and .account == $account and .suspend == false and .image == "dev/coder:mock"
        and .title == "Adam" and .model.endpoint == "chat-gateway" and .model.model == "mock-model"
        and .agent.kind == "coder" and .agent.github.appId == "1"
        and .agent.github.privateKey == {secret: "dev-coder-github", key: "private-key"})"#,
        )?;
        self.sheet.check(
            form,
            "the create names the agent, the owner, the person's sub as the account, suspend false and the deployment's form of the coder",
            &format!("the create's body is not the agent's form: {}", jq(&["-c", ".[0].body"], &puts)?.1),
        );
        let bearer = holds(
            &puts,
            &[],
            r#"[.[0].headers | to_entries[] | select(.key | ascii_downcase == "authorization") | .value] | first | test("^Bearer .")"#,
        )?;
        self.sheet.check(
            bearer,
            "the platform was asked with a bearer token",
            "the create carried no bearer token",
        );
        let state = self.platform.state("dev")?;
        self.sheet.check(
            state == "Ready",
            "the orchestrator polled until the platform said ready",
            &format!("the platform's agent of dev did not reach ready: {state}"),
        );
        Ok(())
    }

    /// The message waited for ready, and went to the person's own agent.
    fn the_order(&mut self, thread: &str, marker: &str) -> Result<()> {
        // The first poll that answered `ready`, not the last: the dispatcher wakes a routed thread's
        // agent again before it sends a row (ANR-1061), and that poll comes after the event.
        let ready = show(
            &self.platform.must("GET", "/requests", None)?,
            &[Arg::Text("p", &self.dev.path)],
            r#"[.requests[] | select(.request.method == "GET" and (.request.url | startswith($p)) and ((.response.body // "") | contains("\"state\":\"ready\"")))]
  | sort_by(.request.loggedDate) | first | .request.loggedDate // empty"#,
        )?;
        let export = self.dev.rpc.export_or(thread, r#"{"events":[]}"#)?;
        let first = jqr(".events[0].at // empty", &export)?;
        let first_ms = jq_or(FIRST_EVENT_MS, &export, "")?;
        let in_order = match (first_ms.parse::<u64>(), ready.parse::<u64>()) {
            (Ok(event), Ok(ready)) => event >= ready,
            _ => false,
        };
        self.sheet.check(
            in_order,
            &format!("the thread's first event ({first}, {first_ms} ms) is not before the platform's first ready answer ({ready} ms)"),
            &format!("the thread's first event ({first}, {} ms) is before the platform's first ready answer ({} ms), or one of them is missing", known(&first_ms), known(&ready)),
        );
        let sent = self.in_own_agent(marker)?;
        self.sheet.check(
            sent >= 1,
            "the message is in the journal of the person's own agent (coder-<owner>), not only at the shared one",
            &format!("the person's own agent was sent no message that holds {marker}"),
        );
        // The deployment's `adam` keeps no journal that can be read here, so "it was not asked" is shown
        // by the answer.
        self.sheet.check(
            holds(&export, &[], OWN_ANSWER)?,
            "the thread holds the person's own agent's answer (\"Data: ...\"), which the deployment's agent never gives",
            "the thread does not hold the answer of the person's own agent",
        );
        Ok(())
    }

    fn a_suspended_agent(&mut self) -> Result<()> {
        let thread = uuid()?;
        self.sheet.say(format!(
            "(b) the holder's first message to a suspended agent, thread {thread}"
        ));
        let marker = format!("own-agent-marker-b-{}", uuid()?);
        let run = self.message(&self.holder, &self.agent, &thread, &format!("hi {marker}"))?;
        self.accepted(" as the holder", run)?;
        let state = self.settled(&self.holder, &thread)?;
        self.ended(&state, "");
        let path = self.holder.path.clone();
        let resumes = self.platform.count("PUT", &path, THE_TAG)?;
        self.sheet.check(
            resumes == "1",
            "the platform saw one PUT If-Match: \"s1\" (the ETag it had just read)",
            &format!("the platform saw {resumes} resumes of {path}, want 1"),
        );
        let resumed = holds(
            &self.platform.requests("PUT", &path)?,
            &[Arg::Text("account", &self.holder.sub)],
            r#".[0].body | fromjson | (.suspend == false and .account == $account and .image == "dev/coder:mock")"#,
        )?;
        self.sheet.check(
            resumed,
            "the resume says suspend: false and carries the form and the holder's account",
            "the resume's body is not suspend: false, the form and the holder's account",
        );
        self.sheet.check(
            self.platform.count("PUT", &path, NOT_THERE)? == "0",
            "a suspended agent is not made a second time",
            "the platform saw a create for a suspended agent",
        );
        self.sheet.check(
            self.platform.state("holder")? == "Ready",
            "the orchestrator polled until the platform said ready",
            "the platform's agent of the holder did not reach ready",
        );
        let sent = self.in_own_agent(&marker)?;
        self.sheet.check(
            sent >= 1,
            "the holder's message is in the journal of the holder's own agent",
            &format!("the holder's own agent was sent no message that holds {marker}"),
        );
        let export = self.holder.rpc.export_or(&thread, r#"{"events":[]}"#)?;
        self.sheet.check(
            holds(&export, &[], OWN_ANSWER)?,
            "the holder's thread holds the person's own agent's answer (\"Data: ...\"), which the deployment's agent never gives",
            "the holder's thread does not hold the answer of the person's own agent",
        );

        // Suspended again: the next message to the same thread resumes it again.
        self.platform.must("POST", "/scenarios/reset", None)?;
        let marker = format!("own-agent-marker-b2-{}", uuid()?);
        let text = format!("thanks {marker}");
        let (code, _) = self.message(&self.holder, &self.agent, &thread, &text)?;
        let state = self.settled(&self.holder, &thread)?;
        let resumes = self.platform.count("PUT", &path, THE_TAG)?;
        if code == "200" && resumes == "2" {
            self.sheet.ok(&format!("a second message to the same thread resumed the agent again (two resumes, thread {state})"));
            let sent = self.in_own_agent(&marker)?;
            self.sheet.check(
                sent >= 1,
                "and reached the same own agent: the thread keeps its agent across messages",
                "the second message did not reach the holder's own agent",
            );
        } else {
            self.sheet.bad(&format!("the second message: HTTP {code}, {resumes} resumes of {path} (want 2), thread '{state}'"));
        }
        Ok(())
    }

    fn the_bound(&mut self) -> Result<()> {
        let thread = uuid()?;
        let bound = self.ready_timeout;
        self.sheet.say(format!("(c) admin's first message to an agent that is never ready, thread {thread} (the bound is {bound}s)"));
        let started = Instant::now();
        let (code, reply) = self.message(&self.admin, &self.agent, &thread, "hi")?;
        let elapsed = started.elapsed().as_secs();
        // Refused before a stream opens, it is the stream's one item, with no HTTP status of its own.
        self.sheet.check(
            ["503", "refused"].contains(&code.as_str()),
            "the run was refused (503 on the old route)",
            &format!(
                "the run answered {code}, want a refusal: {} {}",
                head(&reply.error, 300),
                head(&reply.body, 300)
            ),
        );
        let (low, high) = (bound.saturating_sub(1), bound + 10);
        self.sheet.check(
            (low..=high).contains(&elapsed),
            &format!("it took {elapsed}s: the wait-ready bound ({bound}s), not the dispatch's, and not for ever"),
            &format!("it took {elapsed}s, want between {low}s and {high}s"),
        );
        let words = format!("not ready after {bound}s");
        self.sheet.check(
            error_code(&reply.body)? == "agent_not_ready"
                && error_detail(&reply.body)?.contains(&words),
            &format!("the problem says agent_not_ready and \"{words}\""),
            &format!(
                "the problem is not agent_not_ready after {bound}s: {}",
                head(&reply.body, 300)
            ),
        );
        let path = self.admin.path.clone();
        let polls = self.platform.count("GET", &path, "")?;
        let creates = self.platform.count("PUT", &path, NOT_THERE)?;
        self.sheet.check(
            creates == "1" && number(&polls) >= 3,
            &format!("the platform saw the create and {polls} polls"),
            &format!("the platform saw {creates} creates and {polls} polls of {path} (want 1 and at least 3)"),
        );
        let read = self
            .admin
            .rpc
            .call("getThread", &[Arg::Text("threadId", &thread)])?;
        self.sheet.check(
            !read.ok(),
            "no thread was written for the refused message",
            "a thread was written for the message that was refused",
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::scene::asked;
    use super::super::testing::answering;
    use super::*;

    /// `{"sub":"someone"}` as the payload of a token.
    const TOKEN: &str = "x.eyJzdWIiOiJzb21lb25lIn0.y";

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_PLATFORM_URL", base),
            ("MOCK_REGISTRY_URL", base),
            ("MOCK_OWN_AGENT_URL", base),
            ("AUTH_BEARER", TOKEN),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run_with(&env, sheet, |_| Ok(Box::new(())))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let run = path.ends_with("runAgent");
            let rest = r#"{"state":"done","count":2,"requests":[]}"#;
            (200, if run { "[]" } else { rest }.into())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("FAIL the platform saw 2 conditional creates"));
        assert!(said("or one of them is missing"), "{:?}", sheet.lines);
        assert!(said("FAIL it took 0s, want between 5s and 16s"));
        assert!(said("FAIL a thread was written for the message"));
        assert!(said("provisioner e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_platform_that_does_not_answer_ends_the_scenario() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario("http://127.0.0.1:1", &mut sheet)?, 1);
        assert_eq!(sheet.lines.len(), 2, "{:?}", sheet.lines);
        Ok(())
    }

    #[test]
    fn the_sub_is_read_from_the_token() -> Result<()> {
        let line = format!("Authorization: Bearer {TOKEN}");
        assert_eq!(sub_of(&line)?, "someone");
        assert_eq!(sub_of("Authorization: Bearer t")?, "");
        Ok(())
    }

    #[test]
    fn a_fraction_is_read_as_milliseconds() -> Result<()> {
        let at = |at: &str| {
            jqr(
                FIRST_EVENT_MS,
                &format!(r#"{{"events":[{{"at":"{at}"}}]}}"#),
            )
        };
        assert_eq!(at("1970-01-01T00:00:01.060097Z")?, "1060");
        assert_eq!(at("1970-01-01T00:00:01Z")?, "1000");
        Ok(())
    }

    #[test]
    fn a_stub_is_a_mapping_of_the_machine() -> Result<()> {
        let absent = mapping("dev", "/p", &DEV[1])?;
        assert!(holds(
            &absent,
            &[],
            r#".response.status == 404 and (.response.body | fromjson | .status == 404) and (has("newScenarioState") | not) and (.request | has("headers") | not)"#
        )?);
        let made = mapping("dev", "/p", &DEV[0])?;
        let (_, header) = asked(&made, &[], r#".request.headers["If-None-Match"].equalTo"#)?;
        assert_eq!(header, "*");
        Ok(())
    }
}
