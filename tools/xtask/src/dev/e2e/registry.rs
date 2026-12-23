//! The platform's agent registry (MVP slice 9, ADR 0022): the orchestrator reads the agents the
//! platform provisions live, beside its own, and says so when it cannot.
//!
//! `cargo xtask dev e2e registry` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`). The registry is `mock-registry`, a WireMock stub; the agents it lists are
//! `mock-agent-releases` and `mock-agent`, also WireMock. Its document is `agent-registry/v1` of
//! another-agentic-platform (docs/extensions/agent-registry-v1.md there), here dev/wiremock/registry:
//! `platform-coder` at the card of `mock-agent-releases`, and three agents at the card of `mock-agent`:
//! `platform-restricted` (audience `["agent.use:platform-restricted"]`), `platform-admins` (no
//! audience) and `platform-malformed` (audience `["*","x"]`, which is none). An item's `audience` says
//! who may use the agent (ADR 0045, decision 1): `["*"]` everybody, a value of the person's roles
//! claim, and otherwise administrators only. The scenario changes what `mock-registry` answers through
//! WireMock's admin API and asks the orchestrator through the edge, as the UI does.
//!
//! The checks:
//! * (a) listAgents lists the agents of dev/agents.yaml first, in their order, then `platform-coder`,
//!   titled and tagged by the registry, with the `releases` of ITS CARD; getRegistry says both sources
//!   are `ok`; a thread on it ends `done`, and the mock agent saw the bearer token
//!   AGENT_REGISTRY_AGENT_TOKEN of compose.yaml;
//! * (b) an agent added to the registry shows up within 10 s, without a restart;
//! * (c) a registry that is down leaves the static agents and says so: within 10 s none of its agents
//!   is listed, getRegistry says `platform` is `unavailable`, a run on `platform-coder` is refused as
//!   unavailable and never as not found, and a thread on a static agent still ends `done`;
//! * (d) the registry is read again when it answers;
//! * (e) the audience decides who sees an agent: `dev` (role `user`) is listed `platform-coder` alone,
//!   and for each of the other three the capabilities, a run and a fork are the answers of an id that
//!   does not exist, body for body; `holder@example.com` (roles `user` and
//!   `agent.use:platform-restricted`) has the second too; `admin@example.com` has all four; and the
//!   audience is not a grant: `chat-only@example.com` with that value added to its roles is still
//!   listed `chat` and no agent of the registry.
//!
//! It RESETS the stubs of `mock-registry` first and EMPTIES the journal of `mock-agent-releases`, so
//! run it on a stack you are not in the middle of another scenario on. The registry is left as it was
//! found, and four threads stay behind. Variables (defaults match compose.yaml on one machine):
//! `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com, who must be a plain `user`),
//! `MOCK_REGISTRY_URL`, `MOCK_REGISTRY_PORT` (8084), `MOCK_RELEASES_URL`, `MOCK_AGENT_RELEASES_PORT`
//! (8082), `TIMEOUT` (60, the seconds to wait for a thread to stop), `RPC_TIMEOUT` (60), `AGENT_TOKEN`
//! (what compose.yaml sets AGENT_REGISTRY_AGENT_TOKEN to).

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::rpc::{Arg, Rpc, auth_header, error_code, error_detail};
use super::scene::{curl, edge, made, mock, not_answered, show, stop, verdict};
use super::{Env, Sheet, jq, jqr, require_tools, run_message, uuid, wait_stopped};

const SECOND: Duration = Duration::from_secs(1);
/// The card URLs the registry lists, as the orchestrator reaches them inside the compose network.
const CARD_RELEASES: &str = "http://mock-agent-releases:8080/.well-known/agent-card.json";
const CARD_AGENT: &str = "http://mock-agent:8080/.well-known/agent-card.json";
const SOURCES: &str = r#"[.sources[] | "\(.name):\(.status)"]"#;
const BOTH_OK: &str = r#"["static:ok","platform:ok"]"#;

struct Config {
    dev: Rpc,
    holder: Rpc,
    admin: Rpc,
    /// `chat-only`, whom the audience would admit and whose roles do not.
    chat_only: Rpc,
    email: String,
    registry: String,
    releases: String,
    token: String,
    timeout: u64,
    /// How long a change of the registry may take to show.
    patience: Duration,
    /// The ids of dev/agents.yaml, in order, as one line.
    statics: String,
}

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, root, sheet, SECOND * 10)
}

fn run_with(env: &Env, root: &Path, sheet: &mut Sheet, patience: Duration) -> Result<i32> {
    let body = body(env, root, sheet, patience);
    verdict(sheet, body, "registry e2e")
}

impl Config {
    fn of(env: &Env, root: &Path, patience: Duration) -> Result<Self> {
        let email = env.or("AUTH_EMAIL", "dev@example.com");
        let base = edge(env);
        // Every call but a run is given 30 s.
        let seconds = env.seconds("RPC_TIMEOUT", 30)?.min(30);
        let person = |env: &Env, email: &str| -> Result<Rpc> {
            Ok(Rpc::new(env, &base, auth_header(env, email)?)?.within(seconds))
        };
        // The same subject, with the roles of the token replaced.
        let more = env.with("OIDC_ROLES", "chat-only,agent.use:platform-restricted");
        let file = root.join("dev/agents.yaml");
        let agents = std::fs::read_to_string(&file)
            .with_context(|| format!("FAIL {} does not exist", file.display()))?;
        let statics: Vec<&str> = agents
            .lines()
            .filter_map(|line| line.strip_prefix("- id:"))
            .map(str::trim_start)
            .collect();
        if statics.is_empty() {
            return stop(1, &format!("FAIL {} lists no agent", file.display()));
        }
        Ok(Self {
            dev: person(env, &email)?,
            holder: person(env, "holder@example.com")?,
            admin: person(env, "admin@example.com")?,
            chat_only: person(&more, "chat-only@example.com")?,
            email,
            registry: mock(env, "MOCK_REGISTRY_URL", "MOCK_REGISTRY_PORT", "8084"),
            releases: mock(env, "MOCK_RELEASES_URL", "MOCK_AGENT_RELEASES_PORT", "8082"),
            token: env.or("AGENT_TOKEN", "dev-registry-agent-token"),
            timeout: env.seconds("TIMEOUT", 60)?,
            patience,
            statics: statics.join(" "),
        })
    }

    /// The static ids, then `more`.
    fn listed(&self, more: &str) -> String {
        format!("{} {more}", self.statics)
    }

    /// The registry's stubs are those of its files again.
    fn reset(&self) -> Result<()> {
        self.must("POST", &format!("{}/__admin/mappings/reset", self.registry))
    }

    fn must(&self, method: &str, url: &str) -> Result<()> {
        let (ok, _, said) = curl(&["-fsS", "--max-time", "10", "-X", method, url])?;
        if ok { Ok(()) } else { stop(1, &said) }
    }

    /// Adds a stub that wins over those of the files (priority 1, and the latest of one priority
    /// wins).
    fn stub(&self, name: &str, response: &str) -> Result<()> {
        let stub = made(
            &[Arg::Text("name", name), Arg::Json("response", response)],
            r#"{name: $name, priority: 1, request: {method: "GET", urlPath: "/registry/v1/agents"}, response: $response}"#,
        )?;
        let url = format!("{}/__admin/mappings", self.registry);
        let json = "content-type: application/json";
        let args = [
            "-fsS",
            "--max-time",
            "10",
            "-X",
            "POST",
            &url,
            "-H",
            json,
            "-d",
            &stub,
        ];
        let (ok, _, said) = curl(&args)?;
        if ok { Ok(()) } else { stop(1, &said) }
    }

    /// Asks once a second until `reached` holds. The registry says `Cache-Control: max-age=2`, so a
    /// change shows within a few seconds, and never needs a restart.
    fn wait_for(
        &self,
        sheet: &mut Sheet,
        what: &str,
        reached: impl Fn() -> Result<bool>,
    ) -> Result<()> {
        let deadline = Instant::now() + self.patience;
        loop {
            if reached()? {
                sheet.ok(what);
                return Ok(());
            }
            if Instant::now() >= deadline {
                sheet.bad(&format!("{what} (not within 10 s)"));
                return Ok(());
            }
            std::thread::sleep(SECOND);
        }
    }

    fn lists(&self, id: &str) -> Result<bool> {
        Ok(ids(&self.dev, "all")?.split(' ').any(|i| i == id))
    }

    fn sources(&self, program: &str) -> Result<String> {
        jqr(program, &self.dev.call("getRegistry", &[])?.body)
    }

    /// The state the thread stops in.
    fn stopped(&self, person: &Rpc, thread: &str) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        wait_stopped(person, thread, SECOND, deadline)
    }
}

/// The ids listAgents lists to the person, in order, as one line; `all` is every source.
fn ids(person: &Rpc, source: &str) -> Result<String> {
    show(
        &person.call("listAgents", &[])?.body,
        &[Arg::Text("source", source)],
        r#"[.[] | select($source == "all" or .source == $source) | .id] | join(" ")"#,
    )
}

/// The response of a stub that lists these items as agent-registry/v1.
pub(super) fn listing(items: &str) -> Result<String> {
    made(
        &[Arg::Json("items", items)],
        r#"{
    status: 200,
    headers: {"Content-Type": "application/linkset+json", "Cache-Control": "private, max-age=2"},
    jsonBody: {linkset: [{profile: [{href: "https://agents.vymalo.com/registry/v1"}], item: $items}]}}"#,
    )
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet, patience: Duration) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let config = Config::of(env, root, patience)?;
    let answers = |url: &str| Ok::<_, anyhow::Error>(curl(&["-fsS", "--max-time", "10", url])?.0);
    let ready = format!("{}/readyz", edge(env));
    if !answers(&ready)? {
        return stop(
            2,
            &format!(
                "Nothing answers at {ready}. Start the stack first: docker compose --profile app up -d --build --wait"
            ),
        );
    }
    let health = format!("{}/__admin/health", config.registry);
    if !answers(&health)? {
        return stop(
            2,
            &format!(
                "Nothing answers at {health}: is mock-registry up (docker compose up -d --wait)?"
            ),
        );
    }
    if !config.dev.call("getRegistry", &[])?.ok() {
        return stop(
            2,
            "getRegistry failed: is this an orchestrator that reads a registry (AGENT_REGISTRY_URL in compose.yaml)?",
        );
    }
    // A clean start: the file stubs only, and an empty journal for the agent behind `platform-coder`.
    config.reset()?;
    config.must("DELETE", &format!("{}/__admin/requests", config.releases))?;

    the_registrys_agent(&config, sheet)?;
    an_agent_added(&config, sheet)?;
    let thread = the_registry_down(&config, sheet)?;
    the_registry_again(&config, sheet)?;
    the_audience(&config, sheet, &thread)
}

fn the_registrys_agent(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== (a) the registry's agent");
    config.wait_for(
        sheet,
        "listAgents lists platform-coder (the registry's agent)",
        || config.lists("platform-coder"),
    )?;
    let agents = config.dev.call("listAgents", &[])?.body;
    let coder = |program: &str| {
        jqr(
            &format!(r#".[] | select(.id == "platform-coder") | {program}"#),
            &agents,
        )
    };
    sheet.expect(
        "the agents of dev/agents.yaml come first, in order, then platform-coder",
        &jqr(r#"[.[].id] | join(" ")"#, &agents)?,
        &config.listed("platform-coder"),
    );
    sheet.expect(
        "every agent of dev/agents.yaml is source static",
        &ids(&config.dev, "static")?,
        &config.statics,
    );
    sheet.expect(
        "and none of them has tags (the registry's labels, which a static agent has none of)",
        &jqr(
            r#"[.[] | select(.source == "static") | (.tags // []) | length] | add // 0"#,
            &agents,
        )?,
        "0",
    );
    sheet.expect(
        "platform-coder is source registry, titled and tagged by the registry",
        &coder(r#"[.source, .name, (.tags | join("+"))] | join("|")"#)?,
        "registry|Platform coder|coding+git",
    );
    sheet.expect(
        "its card URL is the registry's item",
        &coder(".cardUrl")?,
        CARD_RELEASES,
    );
    sheet.expect(
        "its releases are those of its own card, not the registry's",
        &coder(
            r#"[.releases.defaultChannel, (.releases.channels | keys | join("+"))] | join("|")"#,
        )?,
        "production|latest+production+staging",
    );
    sheet.expect(
        "getRegistry: the static list and the platform's registry are both ok",
        &both_sources(config)?,
        BOTH_OK,
    );

    let thread = uuid()?;
    sheet.say(format!(
        "thread {thread} (platform-coder): hi from the registry"
    ));
    let (code, reply) = run_message(
        &config.dev,
        "platform-coder",
        &thread,
        "hi from the registry",
        "{}",
        config.timeout,
    )?;
    if code != "200" {
        return not_answered(sheet, "platform-coder", &code, &reply);
    }
    sheet.expect(
        "a thread on platform-coder is delegated and ends done",
        &config.stopped(&config.dev, &thread)?,
        "done",
    );
    let journal = super::fetch_ok(&format!("{}/__admin/requests", config.releases))?;
    sheet.expect(
        "the mock agent saw the bearer token of AGENT_REGISTRY_AGENT_TOKEN",
        &jqr(
            r#"[.requests[] | select(.request.url == "/a2a" and .request.method == "POST") | .request.headers.Authorization // .request.headers.authorization // ""] | unique | join(",")"#,
            &journal,
        )?,
        &format!("Bearer {}", config.token),
    );
    Ok(())
}

fn both_sources(config: &Config) -> Result<String> {
    let registry = config.dev.call("getRegistry", &[])?.body;
    Ok(jq(&["-c", SOURCES], &registry)?.1)
}

fn an_agent_added(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== (b) an agent added to the registry");
    let items = made(
        &[
            Arg::Text("releases", CARD_RELEASES),
            Arg::Text("agent", CARD_AGENT),
        ],
        r#"[
  {href: $releases, type: "application/json", title: "Platform coder", service: ["platform-coder"], tags: ["coding", "git"], audience: ["*"]},
  {href: $agent, type: "application/json", title: "Platform helper", service: ["platform-helper"], tags: ["writing"], audience: ["*"]}]"#,
    )?;
    config.stub("registry lists platform-helper too", &listing(&items)?)?;
    config.wait_for(
        sheet,
        "listAgents lists platform-helper within 10 s, with no restart",
        || config.lists("platform-helper"),
    )?;
    sheet.expect(
        "the registry's agents follow the static ones, in the registry's order",
        &ids(&config.dev, "all")?,
        &config.listed("platform-coder platform-helper"),
    );
    sheet.expect(
        "platform-helper is source registry and tagged writing",
        &jqr(
            r#".[] | select(.id == "platform-helper") | [.source, (.tags | join("+"))] | join("|")"#,
            &config.dev.call("listAgents", &[])?.body,
        )?,
        "registry|writing",
    );
    Ok(())
}

/// The thread on `mock-coder` that ran while the registry was down.
fn the_registry_down(config: &Config, sheet: &mut Sheet) -> Result<String> {
    sheet.say("== (c) the registry is down");
    config.stub("registry is down", r#"{"status": 503}"#)?;
    config.wait_for(
        sheet,
        "listAgents lists none of the registry's agents within 10 s",
        || Ok(ids(&config.dev, "registry")?.is_empty()),
    )?;
    sheet.expect(
        "the static agents of dev/agents.yaml stay, in order",
        &ids(&config.dev, "all")?,
        &config.statics,
    );
    sheet.expect(
        "getRegistry says the platform's registry is unavailable, and why, with no URL",
        &config.sources(
            r#"[.sources[] | select(.name == "platform") | .status, .detail] | join("|")"#,
        )?,
        "unavailable|the registry could not be reached",
    );
    sheet.expect(
        "getRegistry still says the static list is ok",
        &config.sources(r#"[.sources[] | select(.name == "static") | .status] | join(",")"#)?,
        "ok",
    );
    let (code, refusal) = run_message(&config.dev, "platform-coder", &uuid()?, "hi", "{}", 30)?;
    // Refused before the stream opens, it has no HTTP status of its own; the code that is left is not
    // `not_found`: the registry cannot say.
    sheet.check(
        ["503", "refused"].contains(&code.as_str()),
        "a run on platform-coder is refused, not a 404: the registry cannot say",
        &format!("a run on platform-coder answered {code}, want a refusal that is a 503"),
    );
    let not_found = error_code(&refusal.body)? == "not_found";
    sheet.expect(
        "the refusal is not the code of an agent nobody lists",
        if not_found { "1" } else { "0" },
        "0",
    );
    sheet.expect(
        "the problem says the registry is unreachable",
        &error_detail(&refusal.body)?,
        "the agent registry is unreachable",
    );
    // A static agent that has no gate and answers at once.
    let thread = uuid()?;
    let text = "hi while the registry is down";
    let (code, _) = run_message(
        &config.dev,
        "mock-coder",
        &thread,
        text,
        "{}",
        config.timeout,
    )?;
    if code == "200" {
        sheet.expect(
            "a thread on a static agent still ends done while the registry is down",
            &config.stopped(&config.dev, &thread)?,
            "done",
        );
    } else {
        sheet.bad(&format!(
            "runAgent mock-coder answered HTTP {code} while the registry was down"
        ));
    }
    Ok(thread)
}

fn the_registry_again(config: &Config, sheet: &mut Sheet) -> Result<()> {
    sheet.say("== (d) the registry answers again");
    config.reset()?;
    config.wait_for(
        sheet,
        "listAgents lists platform-coder again within 10 s",
        || config.lists("platform-coder"),
    )?;
    sheet.expect(
        "platform-helper is gone with the stub that listed it",
        &ids(&config.dev, "all")?,
        &config.listed("platform-coder"),
    );
    sheet.expect(
        "getRegistry says both sources are ok again",
        &both_sources(config)?,
        BOTH_OK,
    );
    Ok(())
}

/// An agent a person may not use is, to them, an agent that does not exist (ADR 0045, decision 1).
/// `thread` is dev's own, done, so one dev may fork.
fn the_audience(config: &Config, sheet: &mut Sheet, thread: &str) -> Result<()> {
    sheet.say("== (e) the audience of each agent");
    sheet.say(format!("-- {}: role user, no audience value", config.email));
    sheet.expect(
        "dev: listAgents lists the static agents and platform-coder, not platform-restricted, platform-admins or platform-malformed",
        &ids(&config.dev, "all")?,
        &config.listed("platform-coder"),
    );
    sheet.expect(
        "dev: getMe still says the roles patterns, agents read and invoke are the pattern * (point 9 of the decision)",
        &jq(&["-cS", ".agents"], &config.dev.call("getMe", &[])?.body)?.1,
        r#"{"invoke":["*"],"read":["*"]}"#,
    );
    let hidden = [
        "platform-restricted",
        "platform-admins",
        "platform-malformed",
    ];
    Person(config, &config.dev, "dev").is_not_offered(sheet, thread, &hidden)?;

    sheet.say("-- holder@example.com: roles user and agent.use:platform-restricted");
    let holder = Person(config, &config.holder, "holder");
    sheet.expect(
        "holder: listAgents lists platform-coder and platform-restricted of the registry, in its order, and no other",
        &ids(&config.holder, "registry")?,
        "platform-coder platform-restricted",
    );
    sheet.expect(
        "holder: the agents of dev/agents.yaml are all there, first",
        &ids(&config.holder, "static")?,
        &config.statics,
    );
    holder.reads(sheet, "platform-restricted")?;
    if let Some(thread) = holder.has_a_thread(
        sheet,
        "platform-restricted",
        "the holder",
        "holder: a run on platform-restricted is accepted",
    )? {
        holder.is_not_offered(sheet, &thread, &hidden[1..])?;
    }

    sheet.say("-- admin@example.com: role admin");
    let admin = Person(config, &config.admin, "admin");
    sheet.expect(
        "admin: listAgents lists all four of the registry, the one with no audience and the malformed one among them",
        &ids(&config.admin, "registry")?,
        "platform-coder platform-restricted platform-admins platform-malformed",
    );
    for agent in hidden {
        admin.reads(sheet, agent)?;
    }
    admin.has_a_thread(
        sheet,
        "platform-admins",
        "the administrator",
        "admin: a run on platform-admins, which has no audience, is accepted",
    )?;

    sheet.say("-- chat-only@example.com with agent.use:platform-restricted added to its roles");
    sheet.expect(
        "chat-only: listAgents lists the agent chat and no agent of the registry, the audience being no grant of its roles",
        &ids(&config.chat_only, "all")?,
        "chat",
    );
    Ok(())
}

/// One person's view of an agent, and their name in the lines.
struct Person<'a>(&'a Config, &'a Rpc, &'a str);

/// What the three questions about one agent answer.
struct Answers {
    /// The status and the body of its capabilities.
    capabilities: (String, String),
    /// The same of a run, and the thread the run named.
    run: (String, String),
    thread: String,
    /// The status of a fork onto it, and what it says with the id left out.
    fork: (String, String),
}

impl Person<'_> {
    fn asks(&self, parent: &str, agent: &str) -> Result<Answers> {
        let Self(config, rpc, _) = self;
        let call = |procedure: &str, args: &[Arg]| -> Result<(String, String)> {
            let reply = rpc.call(procedure, args)?;
            Ok((reply.status, reply.body))
        };
        let capabilities = call("getAgentCapabilities", &[Arg::Text("agentId", agent)])?;
        let thread = uuid()?;
        let (code, reply) = run_message(rpc, agent, &thread, "hi", "{}", config.timeout)?;
        let target = made(
            &[Arg::Text("agent", agent)],
            "{after: 1, target: {agentId: $agent}}",
        )?;
        let (status, refusal) = call(
            "forkThread",
            &[Arg::Text("threadId", parent), Arg::Json("body", &target)],
        )?;
        Ok(Answers {
            capabilities,
            run: (code, reply.body),
            thread,
            fork: (status, error_detail(&refusal)?.replacen(agent, "_", 1)),
        })
    }

    /// For each agent the person is not offered, the answers are those for an id nobody lists, word
    /// for word: a run writes no thread, and a fork of `parent` onto it is the same refusal.
    fn is_not_offered(&self, sheet: &mut Sheet, parent: &str, agents: &[&str]) -> Result<()> {
        let who = self.2;
        let id = uuid()?;
        let nowhere = format!("platform-nowhere-{}", id.get(..8).unwrap_or_default());
        let nobodys = self.asks(parent, &nowhere)?;
        sheet.expect(
            &format!("{who}: the capabilities of an agent nobody lists are a 404 'no such agent'"),
            &format!(
                "{} {}",
                nobodys.capabilities.0,
                error_detail(&nobodys.capabilities.1)?
            ),
            "404 no such agent",
        );
        sheet.expect(
            &format!("{who}: a run on an agent nobody lists is refused, 'no such agent'"),
            &format!("{} {}", nobodys.run.0, error_detail(&nobodys.run.1)?),
            "refused no such agent",
        );
        sheet.expect(
            &format!("{who}: a fork onto an agent nobody lists is a 400 \"unknown agent\""),
            &format!("{} {}", nobodys.fork.0, nobodys.fork.1),
            "400 unknown agent '_'",
        );
        for agent in agents {
            let hidden = self.asks(parent, agent)?;
            let mut expect = |name: String, got: &str, want: &str| {
                sheet.expect(&format!("{who}: {name}"), got, want);
            };
            expect(
                format!("the capabilities of {agent} are that 404, status and body"),
                &hidden.capabilities.0,
                &nobodys.capabilities.0,
            );
            expect(
                "  the same body, byte for byte".into(),
                &hidden.capabilities.1,
                &nobodys.capabilities.1,
            );
            expect(
                format!("a run on {agent} is that refusal, status and body"),
                &hidden.run.0,
                &nobodys.run.0,
            );
            expect(
                "  the same body, byte for byte".into(),
                &hidden.run.1,
                &nobodys.run.1,
            );
            let id = [Arg::Text("threadId", &hidden.thread)];
            expect(
                "  and it wrote no thread".into(),
                &self.1.status("getThread", &id)?,
                "404",
            );
            expect(
                format!("a fork onto {agent} is that 400, status"),
                &hidden.fork.0,
                &nobodys.fork.0,
            );
            expect(
                "  and the same words, the id the only difference".into(),
                &hidden.fork.1,
                "unknown agent '_'",
            );
        }
        Ok(())
    }

    fn reads(&self, sheet: &mut Sheet, agent: &str) -> Result<()> {
        let status = self
            .1
            .status("getAgentCapabilities", &[Arg::Text("agentId", agent)])?;
        let name = format!("{}: the capabilities of {agent} are a 200", self.2);
        sheet.expect(&name, &status, "200");
        Ok(())
    }

    /// A thread on the agent that ends done; none when the run is not accepted.
    fn has_a_thread(
        &self,
        sheet: &mut Sheet,
        agent: &str,
        whom: &str,
        accepted: &str,
    ) -> Result<Option<String>> {
        let Self(config, rpc, who) = self;
        let thread = uuid()?;
        sheet.say(format!(
            "thread {thread} ({agent}, as {whom}): hi from {whom}"
        ));
        let text = format!("hi from {whom}");
        let (code, _) = run_message(rpc, agent, &thread, &text, "{}", config.timeout)?;
        sheet.expect(accepted, &code, "200");
        if code != "200" {
            return Ok(None);
        }
        sheet.expect(
            &format!("{who}: the thread on {agent} is delegated and ends done"),
            &config.stopped(rpc, &thread)?,
            "done",
        );
        Ok(Some(thread))
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_REGISTRY_URL", base),
            ("MOCK_RELEASES_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run_with(&env, &root(), sheet, Duration::ZERO)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let run = path.ends_with("runAgent");
            (200, if run { "[]" } else { r#"{"state":"done"}"# }.into())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("(not within 10 s)"), "{:?}", sheet.lines);
        assert!(said("FAIL dev: the capabilities of an agent nobody lists"));
        assert!(said("FAIL a run on platform-coder answered 200"));
        assert!(said("FAIL chat-only: listAgents lists the agent chat"));
        assert!(said("registry e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
        Ok(())
    }
}
