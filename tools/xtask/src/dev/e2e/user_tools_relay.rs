//! An agent calls a person's own MCP server (ADR 0046, slice 5): a person who holds `tools.user.add`
//! adds a server (a bearer token), attaches it to a conversation, the chat's model calls it through
//! the thread's endpoint, and the orchestrator relays the call with a credential it leases for that
//! one call, through a client that judges every connection. The agent is `chat` (adam-agent, a folder,
//! on the scripted `mock-model`), the server is `mock-mcp-search`, which `userToolServers.egress` of
//! dev/orchestrator.yaml names. `dev e2e tools` (the deployment's `websearch`) and `dev e2e
//! user-tools` (the procedures, with nothing connected to) each show the half that is not here.
//!
//! `cargo xtask dev e2e user-tools-relay` needs the `app` profile (`docker compose --profile app up -d
//! --build --wait`). The model of `chat` is `mock-persona` (dev/wiremock/model): a message with
//! `[mock:own-search]` selects the script, which calls the last tool it was offered whose name starts
//! with `u-` and ends with `__web_search`, answers from the result, and says that no search server of
//! the person's own is offered when there is none or its call is refused. Since adam-rs ADR 0097
//! decision 4 the tools array of a run is fixed at its first call and carried by the runs that
//! continue it: a tool taken away from a thread stays in the array and adam refuses its call, so on
//! the same thread "not offered" reads as "called, refused before the server".
//!
//! THE CREDENTIAL. The person's token is made up for the run and starts with the prefix
//! `mock-mcp-search` accepts (`MOCK_MCP_TOKEN_PREFIX` in compose.yaml). The mock journals the SHA-256 of
//! the token a call carried and the `Host` it named, which shows that the call carried exactly that
//! token and which name it went to. The run makes up four secrets (the token, the credential of the
//! server the guard refuses, a wrong key, and the key that replaces it): none may be found in anything
//! the system says.
//!
//! The checks:
//! * `tool-maker@example.com` adds "My search": connected, ready, theirs, the token in no answer; the
//!   picker lists it and shows no URL, kind, state, revision or secret of it;
//! * THE CALL. A thread created with it attached ends `done`; the model was offered
//!   `<u-id>__web_search`, and not the deployment's tool, and got the result back; the answer cites the
//!   mock's first link; the log has one `tools_attached` and EXACTLY ONE tool step, the frames say the
//!   same; the mock was called once, with that query, on the name of the URL, carrying THE TOKEN and
//!   none of the deployment's header, after a handshake and a listing;
//! * ANOTHER PERSON'S ID. `tool-maker-2` naming that id in a run is refused, nothing is created, and
//!   the mock was called no more;
//! * REVOCATION. The same person with a token whose role was taken away: the picker still lists the
//!   server, `unavailable`, `not_permitted`; the NEXT MESSAGE detaches it, in the commit that records
//!   the message, the call is refused before the server, and the server itself is as it was; attaching
//!   it is 422 `tool_server_unavailable`;
//! * THE PERMISSION BACK. `putThreadTools` attaches the server and the next message calls it;
//! * DETACH. `putThreadTools` with an empty list: the call is refused before the server again;
//! * THE GUARD AT THE CONNECTION. A second server at `mock-mcp-search.strangers.test`, an alias of the
//!   same container that the allow list admits by `*.strangers.test`, which names a host and never
//!   lifts the ban on a private address: the URL is accepted and the server is `ready`, a thread with
//!   it attached is answered without the tool, and THE MOCK WAS SENT NOTHING under that name, nor the
//!   credential; the orchestrator's log says the rule was `private-address`, which is the guard and not
//!   an unreachable name; the refusal changes no state of the server;
//! * A WRONG KEY. A server whose token the mock does not accept: the model is offered nothing and the
//!   definition becomes `needs_reauth`; attaching it is then 422 `tool_server_needs_auth`; a new key
//!   makes it ready again, and the next message calls it with the NEW token;
//! * NO SECRET. None of the four is in any answer of the API, the export, the frames, the thread, the
//!   journals of the mocks, or the logs of the orchestrator and of the chat agent (docker compose:
//!   skipped on a machine without the stack, a FAILURE in CI and with `REQUIRE_DOCKER=1`);
//! * the servers the run added are deleted, and the list is empty.
//!
//! A journal or a log that cannot be read is a FAIL, never an empty one (an empty journal would pass
//! every check that something was NOT sent), and every "was not offered" check follows one that the
//! model was asked at all. However the scenario ends, a process of its own then deletes the servers
//! of `tool-maker`, so that none is left holding a sealed credential.
//!
//! It EMPTIES the journals of `mock-model` and `mock-mcp-search` at the start of each part, so run it on
//! a stack you are not in the middle of another scenario on, and it does not read `OIDC_ROLES` and
//! `AUTH_BEARER`, which would give the person with and without the role one token. Variables (defaults
//! match compose.yaml on one machine): `BASE_URL`, `EDGE_PORT` (8080), `OIDC_URL`, `MOCK_OIDC_PORT`
//! (8099), `MOCK_MODEL_URL`, `MOCK_MODEL_PORT` (8094), `MOCK_MCP_SEARCH_URL`, `MOCK_MCP_SEARCH_PORT`
//! (8096), `MOCK_HOST` and `MOCK_PORT` (mock-mcp-search, 8080: where the ORCHESTRATOR connects),
//! `STRANGER_HOST` (mock-mcp-search.strangers.test), `USER_TOKEN_PREFIX` (user-token-), `TIMEOUT` (120,
//! the seconds to wait for a thread to stop), `RPC_TIMEOUT` (60), `REQUIRE_DOCKER`.

use anyhow::Result;

use super::delete::sha256;
use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code};
use super::scene::{
    Said, docker_required, edge, forget_tool_servers, give_up, held, holds, log_of_service, made,
    mock, no_stack, not_answered, outcome, permitted, same, show, show_or, tool_server, verdict,
    wait_for,
};
use super::tidy::{Watch, watched};
use super::tools::{CARD, FRAME_STEP, FRAME_STEPS, LINK, reset_calls};
use super::user_tools::{is_id, signed};
use super::{
    Env, Sheet, fetch_ok, head, jq, jq_or, jqr, require_agents, require_tools, reset_journal,
    run_message, uuid,
};

const MAKER: &str = "tool-maker@example.com";
const BEARER: &str = r#"{"kind":"bearer"}"#;
const NOT_OFFERED: &str = "No search server of your own";
const QUESTION: &str = "[mock:own-search] Who won the football world cup in 2014?";
const CONNECTED: &str = r#"[.state, .status] | join(",")"#;
/// Every tool step of an export after `$since`, in order. The loader `load__group__mine` is a tool of
/// the agent's own: its step is not the relayed call.
const STEPS: &str = r#"[.events[] | select(.seq > $since and .kind == "agent_step" and .data.kind == "tool" and ((.data.label // "") | test("load"; "i") | not))]"#;

struct Config {
    model: String,
    search: String,
    /// The name and port the orchestrator connects to, and the alias only a `*.` entry admits.
    own: String,
    stranger: String,
    timeout: u64,
    docker: Docker,
    docker_required: bool,
}

struct People {
    maker: Rpc,
    /// Another tool-maker.
    maker2: Rpc,
    /// The same person, subject and address, with the role taken away.
    limited: Rpc,
}

struct Secrets {
    ok: String,
    guard: String,
    bad: String,
    new: String,
}

impl Secrets {
    fn new(prefix: &str) -> Result<Self> {
        let stamp = uuid()?;
        Ok(Self {
            ok: format!("{prefix}{stamp}-ok"),
            guard: format!("{prefix}{stamp}-guard"),
            bad: format!("wrong-key-{stamp}"),
            new: format!("{prefix}{stamp}-rekeyed"),
        })
    }
}

/// A thread, its export and its frames.
struct Snapshot {
    thread: String,
    export: String,
    frames: String,
}

impl Snapshot {
    /// The final words of the agent after `since`.
    fn answer(&self, since: &str) -> Result<String> {
        show(
            &self.export,
            &[Arg::Json("since", since)],
            r#"[.events[] | select(.seq > $since and .kind == "agent_message" and .data.final == true) | .data.text] | last // empty"#,
        )
    }

    /// What `program` makes of the tool steps after `since`.
    fn steps(&self, since: &str, program: &str) -> Result<String> {
        show(
            &self.export,
            &[Arg::Json("since", since)],
            &format!("{STEPS}{program}"),
        )
    }

    fn attached(&self) -> Result<String> {
        jqr(r#"(.tools // []) | join(",")"#, &self.thread)
    }
}

struct Scene<'a> {
    config: Config,
    sheet: &'a mut Sheet,
    said: Said,
    people: People,
    secrets: Secrets,
    /// What the journals of the mocks held, for the search for secrets at the end.
    journals: String,
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, Docker::of(vec!["docker".into()]), watched)
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: Docker, watch: Watch) -> Result<i32> {
    // Both would give the person and the person with a role taken away the same token.
    let env = env.without(&["OIDC_ROLES", "AUTH_BEARER"]);
    let body = body(&env, sheet, docker, watch);
    verdict(sheet, body, "user tools relay e2e")
}

/// Deletes the servers of the person, once the scenario has ended.
pub(super) fn tidy(env: &Env) -> Result<()> {
    let env = env.without(&["OIDC_ROLES", "AUTH_BEARER"]);
    let person = Rpc::new(&env, &edge(&env), auth_header(&env, MAKER)?)?;
    forget_tool_servers(&mut Said::default(), &person)
}

fn body(env: &Env, sheet: &mut Sheet, docker: Docker, watch: Watch) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let port = env.or("MOCK_PORT", "8080");
    let config = Config {
        model: mock(env, "MOCK_MODEL_URL", "MOCK_MODEL_PORT", "8094"),
        search: mock(env, "MOCK_MCP_SEARCH_URL", "MOCK_MCP_SEARCH_PORT", "8096"),
        own: format!("{}:{port}", env.or("MOCK_HOST", "mock-mcp-search")),
        stranger: format!(
            "{}:{port}",
            env.or("STRANGER_HOST", "mock-mcp-search.strangers.test")
        ),
        timeout: env.seconds("TIMEOUT", 120)?,
        docker,
        docker_required: docker_required(env),
    };
    let user = env.with("OIDC_ROLES", "user");
    let maker2 = "tool-maker-2@example.com";
    let people = People {
        maker: signed(env, sheet, MAKER, MAKER)?,
        maker2: signed(env, sheet, maker2, maker2)?,
        limited: signed(&user, sheet, MAKER, &format!("{MAKER} with another role"))?,
    };
    sheet.ok("the mock issuer gave a token to the person, to another tool-maker, and to the person again with a role that cannot add servers");
    require_agents(&people.maker, &["chat"])?;
    let mut scene = Scene {
        config,
        sheet,
        said: Said::default(),
        people,
        secrets: Secrets::new(&env.or("USER_TOKEN_PREFIX", "user-token-"))?,
        journals: String::new(),
    };
    let me = scene.call("getMe as the person", maker, "getMe", &[], "200")?;
    if !permitted(&me, "tools.user.add")?.0 {
        return give_up(
            scene.sheet,
            "the person lacks tools.user.add: is dev/orchestrator.yaml's role tool-maker there?",
        );
    }
    scene.sheet.ok("the person holds tools.user.add");
    // From here an end, whatever the reason, clears the person's servers.
    let _tidied = watch(&["user-tools-relay"])?;
    forget_tool_servers(&mut scene.said, &scene.people.maker)?;
    let own = scene.a_server()?;
    let thread = scene.the_call(&own)?;
    scene.another_person(&own)?;
    scene.revocation(&own, &thread)?;
    scene.the_permission_back(&own, &thread)?;
    scene.detach(&own, &thread)?;
    let guard = scene.the_guard()?;
    let wrong = scene.a_wrong_key(&thread)?;
    scene.no_secret_anywhere(&guard)?;
    scene.cleaning_up(&[own, guard, wrong])
}

fn maker(people: &People) -> &Rpc {
    &people.maker
}

fn limited(people: &People) -> &Rpc {
    &people.limited
}

fn field(body: &str, program: &str) -> Result<String> {
    jq_or(program, body, "unreadable")
}

/// What `program` makes of the entry `id` of a list.
fn entry(body: &str, list: &str, id: &str, program: &str) -> Result<String> {
    show_or(
        body,
        &[Arg::Text("id", id)],
        &format!(r#"[{list}[] | select(.id == $id) | {program}] | join(" ")"#),
        "unreadable",
    )
}

fn or<'a>(text: &'a str, nothing: &'a str) -> &'a str {
    if text.is_empty() { nothing } else { text }
}

fn attach(ids: &[&str]) -> Result<String> {
    let ids: Vec<String> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    made(
        &[Arg::Json("ids", &format!("[{}]", ids.join(",")))],
        "{servers: $ids}",
    )
}

impl Scene<'_> {
    fn same(&mut self, name: &str, got: &str, want: &str) {
        same(self.sheet, name, got, want);
    }

    /// A call that must answer `want`; its body.
    fn call(
        &mut self,
        name: &str,
        who: fn(&People) -> &Rpc,
        procedure: &str,
        args: &[Arg],
        want: &str,
    ) -> Result<String> {
        let reply = self.said.call(who(&self.people), procedure, args)?;
        self.same(name, &reply.status, want);
        Ok(reply.body)
    }

    fn put(
        &mut self,
        name: &str,
        who: fn(&People) -> &Rpc,
        thread: &str,
        ids: &[&str],
        want: &str,
    ) -> Result<String> {
        let body = attach(ids)?;
        let args = [Arg::Text("threadId", thread), Arg::Json("body", &body)];
        self.call(name, who, "putThreadTools", &args, want)
    }

    fn create(&mut self, name: &str, server: [&str; 3]) -> Result<String> {
        let [label, host, secret] = server;
        let url = format!("http://{host}/mcp");
        let body = tool_server(label, &url, BEARER, Some(secret))?;
        let args = [Arg::Json("body", &body)];
        self.call(name, maker, "createUserToolServer", &args, "200")
    }

    /// One message to the chat, with `server` attached by the run or none.
    fn message(
        &mut self,
        who: fn(&People) -> &Rpc,
        thread: &str,
        text: &str,
        server: Option<&str>,
    ) -> Result<(String, Reply)> {
        let props = match server {
            Some(id) => made(&[Arg::Text("id", id)], r#"{"vymalo.tools": [$id]}"#)?,
            None => "{}".into(),
        };
        let person = who(&self.people);
        let (code, reply) = run_message(person, "chat", thread, text, &props, self.config.timeout)?;
        self.said.keep(&reply.body);
        Ok((code, reply))
    }

    /// A message that is accepted, and the thread as it is once it ended done.
    fn answered(
        &mut self,
        name: &str,
        who: fn(&People) -> &Rpc,
        thread: &str,
        text: &str,
        server: Option<&str>,
    ) -> Result<Snapshot> {
        let (code, _) = self.message(who, thread, text, server)?;
        self.same(name, &code, "200");
        self.ended(who, thread)
    }

    fn ended(&mut self, who: fn(&People) -> &Rpc, thread: &str) -> Result<Snapshot> {
        let states = ["done", "blocked"];
        let state = wait_for(who(&self.people), thread, &states, self.config.timeout)?;
        self.same("the thread ended done", &state, "done");
        self.snapshot(who, thread)
    }

    /// Something that proves a thing did NOT happen cannot be read: an empty stand-in would pass
    /// those checks, so the scenario ends.
    fn unreadable<T>(&mut self, what: &str, why: &str) -> Result<T> {
        give_up(self.sheet, &format!("{what}: {}", head(why, 200)))
    }

    fn snapshot(&mut self, who: fn(&People) -> &Rpc, thread: &str) -> Result<Snapshot> {
        let person = who(&self.people).clone();
        let id = [Arg::Text("threadId", thread)];
        let view = person.call("getThread", &id)?;
        if !view.ok() {
            return self.unreadable(&format!("getThread {thread} failed"), &view.error);
        }
        let export = self.export(&person, thread)?;
        let frames = person.frames("connectThread", &[id[0], Arg::Text("mode", "run")], None)?;
        if !frames.ok() {
            let what = format!("the frames of {thread} cannot be read");
            return self.unreadable(&what, &frames.error);
        }
        let frames = super::scene::events(&frames.body)?;
        for text in [&view.body, &export, &frames] {
            self.said.keep(text);
        }
        Ok(Snapshot {
            thread: view.body,
            export,
            frames,
        })
    }

    fn export(&mut self, person: &Rpc, thread: &str) -> Result<String> {
        let export = person.export(thread)?;
        if !export.ok() {
            return self.unreadable(&format!("exportThread {thread} failed"), &export.error);
        }
        if !holds(&export.body, &[], r#".events | type == "array""#)? {
            return self.unreadable(&format!("the export of {thread} has no events list"), "");
        }
        Ok(export.body)
    }

    /// The last event of the thread's log: what comes after is the next part's.
    fn mark(&mut self, thread: &str) -> Result<String> {
        let person = self.people.maker.clone();
        let export = self.export(&person, thread)?;
        let (read, last) = jq(&["-er", "[.events[].seq] | max"], &export)?;
        if !read {
            return self.unreadable(&format!("the export of {thread} holds no event"), "");
        }
        Ok(last)
    }

    /// Both journals start empty. What each held before is kept for the search for secrets.
    fn reset_journals(&mut self) -> Result<()> {
        self.keep_journals()?;
        for (base, code) in [
            (&self.config.model, reset_journal(&self.config.model)?),
            (&self.config.search, reset_calls(&self.config.search)?),
        ] {
            if code != "200" {
                self.sheet
                    .bad(&format!("journal reset: {base} answered HTTP {code}"));
            }
        }
        Ok(())
    }

    fn keep_journals(&mut self) -> Result<()> {
        let (model, search) = (&self.config.model, &self.config.search);
        // A request no script answers is a failure of this scenario's own part, not of what ran before
        // it: the first call has no part behind it.
        if !self.journals.is_empty() {
            let unmatched = fetch_ok(&format!("{model}/__admin/requests/unmatched"))?;
            match jq_or(".requests | length", &unmatched, "")?.as_str() {
                "0" => {}
                "" => self.sheet.bad(&format!("the requests no script of mock-model answers cannot be read ({model}/__admin/requests/unmatched)")),
                n => self
                    .sheet
                    .bad(&format!("mock-model got {n} request(s) no script answers")),
            }
        }
        // What cannot be read cannot be searched for secrets: said, rather than search nothing.
        let requests = fetch_ok(&format!("{model}/__admin/requests"))?;
        if requests.is_empty() {
            self.sheet.bad(&format!("the request journal of mock-model cannot be read ({model}/__admin/requests): the secrets cannot be looked for in it"));
        }
        let calls = fetch_ok(&format!("{search}/__journal"))?;
        if calls.is_empty() {
            self.sheet.bad(&format!("the journal of mock-mcp-search cannot be read ({search}/__journal): the secrets cannot be looked for in it"));
        }
        self.journals.push_str(&requests);
        self.journals.push_str(&calls);
        Ok(())
    }

    /// The bodies of the requests of mock-persona since the last reset, the oldest first.
    fn asked_of_the_model(&mut self) -> Result<String> {
        let url = format!("{}/__admin/requests", self.config.model);
        let journal = fetch_ok(&url)?;
        if journal.is_empty() {
            let what = format!("the request journal of mock-model cannot be read ({url})");
            return self.unreadable(&what, "");
        }
        let (read, requests) = jq(
            &[
                "-c",
                r#"[.requests | reverse | .[].request.body | fromjson? | select(.model == "mock-persona")]"#,
            ],
            &journal,
        )?;
        if !read {
            return self.unreadable(
                "the request journal of mock-model is not a WireMock journal",
                "",
            );
        }
        Ok(requests)
    }

    /// The journals of mock-mcp-search.
    fn sent_to_the_search(&mut self) -> Result<String> {
        let url = format!("{}/__journal", self.config.search);
        let journal = fetch_ok(&url)?;
        if journal.is_empty() {
            let what = format!("the journal of mock-mcp-search cannot be read ({url})");
            return self.unreadable(&what, "");
        }
        let lists = r#"(.calls | type == "array") and (.requests | type == "array")"#;
        if !holds(&journal, &[], lists)? {
            return self.unreadable(
                "the journal of mock-mcp-search has no calls and requests lists",
                "",
            );
        }
        Ok(journal)
    }

    /// The control of every "was not offered" check, which holds of a request that was never made.
    fn model_asked(&mut self, requests: &str, what: &str) -> Result<()> {
        let n = jqr("length", requests)?;
        self.sheet.check(
            n.parse::<u64>().unwrap_or(0) >= 1,
            &format!("the model was asked ({n} request(s) for {what}), so what it was offered is what the checks below read"),
            &format!("the model got no request for {what} ('{n}'): \"was not offered\" would be true of anything"),
        );
        Ok(())
    }

    /// On a thread whose array still holds a tool taken away from it, the model's last request ends
    /// with the result of its call, and that holds nothing of the mock search: adam refused the call
    /// before the server.
    fn refused_call(&mut self, requests: &str, what: &str) -> Result<()> {
        self.model_asked(requests, what)?;
        let last = jq(&["-c", "last // {} | .messages[-1] // {}"], requests)?.1;
        let role = jqr(r#".role // "none""#, &last)?;
        if role != "tool" {
            self.sheet.bad(&format!("{what}: the model's last request does not end with a tool result (it ends with '{role}')"));
            return Ok(());
        }
        let content = jqr(
            r#".content // "" | if type == "string" then . else tostring end"#,
            &last,
        )?;
        self.sheet.check(
            !content.contains("mock-search"),
            &format!("{what}: the call to the tool still in the array was refused, with nothing of the search: '{}'", head(&content, 160)),
            &format!("{what}: the call to the tool taken away got the search's results"),
        );
        Ok(())
    }

    /// The answer after `since` cites the first link of the mock search.
    fn cites(&mut self, snapshot: &Snapshot, since: &str) -> Result<()> {
        let answer = snapshot.answer(since)?;
        self.sheet.check(
            answer.contains(LINK),
            "the answer cites the first link of the mock search",
            &format!("the answer does not cite the link: '{answer}'"),
        );
        Ok(())
    }

    fn says_none_is_offered(&mut self, answer: &str, ok: &str) {
        self.sheet.check(
            answer.starts_with(NOT_OFFERED),
            ok,
            &format!(
                "the answer is not \"{NOT_OFFERED}...\": '{}'",
                or(answer, "nothing")
            ),
        );
    }

    fn no_calls(&mut self, name: &str, want: &str) -> Result<()> {
        let journal = self.sent_to_the_search()?;
        self.same(name, &jqr(".calls | length", &journal)?, want);
        Ok(())
    }

    /// The person adds "My search"; its id.
    fn a_server(&mut self) -> Result<String> {
        let own = self.config.own.clone();
        self.sheet.say(format!(
            "== the person adds \"My search\" at http://{own}/mcp"
        ));
        let token = self.secrets.ok.clone();
        let made = self.create(
            "createUserToolServer, a server with a bearer token",
            ["My search", &own, &token],
        )?;
        self.same(
            "  it is connected and ready, theirs, and holds a credential",
            &field(
                &made,
                r#"[.state, .status, .own, .hasCredential, .auth.kind] | map(tostring) | join(",")"#,
            )?,
            "connected,ready,true,true,bearer",
        );
        let id = field(&made, ".id")?;
        self.sheet.check(
            is_id(&id),
            &format!("  its id is u- and ten characters: {id}"),
            &format!("  its id is '{id}'"),
        );
        let picker = self.call("listToolServers", maker, "listToolServers", &[], "200")?;
        self.same(
            "  lists it, named, theirs and ready",
            &entry(
                &picker,
                ".",
                &id,
                r#"[.name, (.own | tostring), .status] | join(",")"#,
            )?,
            "My search,true,ready",
        );
        self.same(
            "  and shows no URL, kind, state, revision or secret of it",
            &show_or(
                &picker,
                &[Arg::Text("id", &id)],
                "[.[] | select(.id == $id) | (.url != null) or (.auth != null) or (.state != null) or (.revision != null) or (.secret != null)] | any | tostring",
                "unreadable",
            )?,
            "false",
        );
        let host = own.split(':').next().unwrap_or_default();
        self.sheet.check(
            !picker.contains(host),
            "  the list does not name the server's address",
            &format!("  the list names the server's address ({host})"),
        );
        Ok(id)
    }

    /// The call, on the thread it gives.
    fn the_call(&mut self, own: &str) -> Result<String> {
        self.reset_journals()?;
        let thread = uuid()?;
        self.sheet.say(format!(
            "== the call: thread {thread} (chat), the server attached by the run that creates it"
        ));
        let (code, reply) = self.message(maker, &thread, QUESTION, Some(own))?;
        if code != "200" {
            return not_answered(self.sheet, "chat", &code, &reply);
        }
        self.same(
            "the run stream ended with RUN_FINISHED (success)",
            &outcome(&reply.body)?,
            "success",
        );
        let one = self.ended(maker, &thread)?;
        self.same(
            "the thread says it has the server attached",
            &one.attached()?,
            own,
        );
        let answer = one.answer("0")?;
        self.sheet
            .say(format!("the chat said: {}", or(&answer, "<nothing>")));
        self.sheet.check(
            answer.contains(LINK),
            "the answer cites the first link of the mock search",
            &format!("the answer does not cite {LINK} (the tool was not offered or not called, or its result did not go back to the model)"),
        );
        self.sheet.check(
            !answer.starts_with(NOT_OFFERED),
            "the chat did not say that none is offered",
            "the chat says no search server of the person's own is offered: the server was not listed on the thread's endpoint",
        );
        let query = self.one_step(&one, own)?;
        self.what_the_search_was_sent(&query)?;
        self.what_the_model_was_sent(own)?;
        Ok(thread)
    }

    /// The step of the call, in the log and in the frames; its query.
    fn one_step(&mut self, one: &Snapshot, own: &str) -> Result<String> {
        self.same(
            "the log has one tools_attached, of the id, by the person",
            &jqr(
                r#"[.events[] | select(.kind == "tools_attached") | "\(.data.servers | join(",")) \(.actor.type)"] | join(" | ")"#,
                &one.export,
            )?,
            &format!("{own} user"),
        );
        let icon = format!("mcp-server:{own}");
        for (name, program, want) in [
            (
                "exactly one tool step (one id, two events)",
                r#" | [(map(.data.id) | unique | length), length] | join(" ")"#,
                "1 2",
            ),
            (
                "the step runs, then completes",
                r#" | [.[] | "\(.data.phase):\(.data.state)"] | join(" ")"#,
                "start:running end:completed",
            ),
            (
                "both events carry the icon mcp-server:<the id>",
                r#" | map(.data.icon) | unique | join(" ")"#,
                &icon,
            ),
            (
                "the label is the server's name the person typed and the tool's",
                r#" | map(.data.label) | unique | join(" ")"#,
                "My search · web_search",
            ),
        ] {
            self.same(name, &one.steps("0", program)?, want);
        }
        let query = one.steps("0", " | first | .data.input.query // empty")?;
        self.sheet.check(
            query.contains("world cup"),
            &format!("the step's start carries the call's input, the query \"{query}\""),
            &format!(
                "the step's start carries no input with the query (input.query: '{}')",
                or(&query, "none")
            ),
        );
        let output = one.steps("0", " | last | .data.output.text // empty")?;
        self.sheet.check(
            output.contains(LINK),
            "the step's end carries the output, the links of the mock search",
            "the step's end carries no output with a link of the mock search",
        );
        self.same(
            "the step is not an error",
            &one.steps("0", " | last | .data.output.error // false")?,
            "false",
        );
        self.same(
            "a vymalo.tools card says the server was attached",
            &jqr(CARD, &one.frames)?,
            own,
        );
        self.same(
            "one tool step in the frames, with the icon, running and then completed",
            &jqr(&format!("{FRAME_STEPS}{FRAME_STEP}"), &one.frames)?,
            &format!("1 {icon} running>completed"),
        );
        Ok(query)
    }

    fn what_the_search_was_sent(&mut self, query: &str) -> Result<()> {
        self.sheet.say("== what the mock was sent");
        let journal = self.sent_to_the_search()?;
        let own = self.config.own.clone();
        let digest = sha256(self.secrets.ok.as_bytes())?;
        for (name, program, want) in [
            ("one call of the tool", ".calls | length", "1"),
            (
                "  web_search, with the query of the step",
                r#".calls[0] | "\(.tool) \(.arguments.query)""#,
                &format!("web_search {query}"),
            ),
            ("  on the name the person's URL has", ".calls[0].host", &own),
            (
                "  carrying the person's token (the SHA-256 of the one it carried is the token's)",
                ".calls[0].token_sha256",
                &digest,
            ),
            (
                "  and not the header of the deployment's websearch server",
                r#".calls[0].headers["x-search-tenant"] // "absent""#,
                "absent",
            ),
        ] {
            self.same(name, &jqr(program, &journal)?, want);
        }
        // A set difference, not `contains`: `notifications/initialized` holds `initialize`.
        self.same(
            "initialize, tools/list and tools/call all reached it under that name too (the journal sees names), by exact method",
            &show(
                &journal,
                &[Arg::Text("h", &own)],
                r#"(["initialize", "tools/list", "tools/call"] - [.requests[] | select(.host == $h) | .rpc]) | if length == 0 then "none missing" else join(",") end"#,
            )?,
            "none missing",
        );
        Ok(())
    }

    fn what_the_model_was_sent(&mut self, own: &str) -> Result<()> {
        self.sheet.say("== what the model was sent");
        let requests = self.asked_of_the_model()?;
        self.same(
            "three model requests: the load of the attached tools, the call and then the answer",
            &jqr("length", &requests)?,
            "3",
        );
        let names = offered(&requests, 1)?;
        let has = |tool: &str| names.split(' ').any(|n| n == tool);
        self.sheet.check(
            has(&format!("{own}__web_search")),
            &format!("the model was offered {own}__web_search, the relayed tool (tools: {names})"),
            &format!(
                "the model was offered '{}', want {own}__web_search among them",
                or(&names, "no tool")
            ),
        );
        self.sheet.check(
            !has("websearch__web_search"),
            "and not the deployment's websearch__web_search",
            "the model was offered the deployment's websearch__web_search, which this thread does not have attached",
        );
        let result = jqr(
            r#"[.[2].messages // [] | .[] | select(.role == "tool") | .content] | last // empty"#,
            &requests,
        )?;
        self.sheet.check(
            result.contains(LINK),
            "the result of the search went back to the model",
            "the second model request holds no search result",
        );
        Ok(())
    }

    fn another_person(&mut self, own: &str) -> Result<()> {
        self.sheet.say("== another person names the id");
        let foreign = uuid()?;
        let text = "[mock:own-search] hello";
        let (code, _) = self.message(|p| &p.maker2, &foreign, text, Some(own))?;
        // A run refused before its stream opens has no HTTP status of its own: it is `refused`.
        self.same("tool-maker-2 attaching it in a run is refused (an id nobody of theirs has, as one that never existed)", &code, "refused");
        let id = [Arg::Text("threadId", &foreign)];
        let status = self.people.maker2.status("getThread", &id)?;
        self.same("  and creates no thread", &status, "404");
        self.no_calls("  and the mock was called no more", "1")
    }

    fn revocation(&mut self, own: &str, thread: &str) -> Result<()> {
        self.sheet
            .say("== revocation: the same person, with a role that cannot add servers");
        let me = self.call("getMe with that token", limited, "getMe", &[], "200")?;
        if permitted(&me, "tools.user.add")?.0 {
            return give_up(
                self.sheet,
                "the token with the role taken away still holds tools.user.add (does dev/mock-oidc take OIDC_ROLES?)",
            );
        }
        self.sheet.ok("it does not hold tools.user.add");
        let picker = self.call(
            "listToolServers with it",
            limited,
            "listToolServers",
            &[],
            "200",
        )?;
        self.same(
            "  still lists the server, unavailable and not permitted",
            &entry(&picker, ".", own, r#"[.status, .reason] | join(",")"#)?,
            "unavailable,not_permitted",
        );
        let since = self.mark(thread)?;
        self.reset_journals()?;
        let two = self.answered(
            "a message on the thread that has it is accepted",
            limited,
            thread,
            "[mock:own-search] And now?",
            None,
        )?;
        let attached = jqr("(.tools // []) | length", &two.thread)?;
        self.same("the thread has none attached", &attached, "0");
        self.same(
            "one tools_detached, of the id, and before the message it came with",
            &show(
                &two.export,
                &[Arg::Json("since", &since)],
                r#"[.events[] | select(.seq > $since)] as $new
    | ([$new[] | select(.kind == "tools_detached") | .seq] | first) as $d | ([$new[] | select(.kind == "user_message") | .seq] | first) as $m
    | [([$new[] | select(.kind == "tools_detached") | .data.servers | join(",")] | join(" ")), (($d != null and $m != null and $d < $m) | tostring)] | join(" ")"#,
            )?,
            &format!("{own} true"),
        );
        self.says_none_is_offered(
            &two.answer(&since)?,
            "the answer says that no search server of their own is offered",
        );
        let requests = self.asked_of_the_model()?;
        self.refused_call(&requests, "the message after the permission was taken away")?;
        self.no_calls("the mock was called no more", "0")?;
        let list = self.call(
            "listUserToolServers with it: the server is as it was (connected)",
            limited,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.same(
            "  connected, with its credential, and not usable for them (unavailable, not_permitted)",
            &entry(
                &list,
                ".servers",
                own,
                r#"[.state, (.hasCredential | tostring), .status, .reason] | join(",")"#,
            )?,
            "connected,true,unavailable,not_permitted",
        );
        let refusal = self.put(
            "attaching it is refused to them: putThreadTools",
            limited,
            thread,
            &[own],
            "422",
        )?;
        self.same(
            "  with the code tool_server_unavailable",
            &error_code(&refusal)?,
            "tool_server_unavailable",
        );
        Ok(())
    }

    /// The mock was called once, with the token `secret`.
    fn called_once_with(&mut self, name: &str, secret: &str) -> Result<()> {
        let journal = self.sent_to_the_search()?;
        self.same(
            name,
            &jqr(
                r#"[(.calls | length), .calls[0].token_sha256] | join(" ")"#,
                &journal,
            )?,
            &format!("1 {}", sha256(secret.as_bytes())?),
        );
        Ok(())
    }

    fn the_permission_back(&mut self, own: &str, thread: &str) -> Result<()> {
        self.sheet
            .say("== the permission back: attach by PUT, and the next message calls the server");
        let set = self.put("putThreadTools with the id", maker, thread, &[own], "200")?;
        self.same(
            "  the set after the change",
            &field(&set, r#".servers | join(",")"#)?,
            own,
        );
        let since = self.mark(thread)?;
        self.reset_journals()?;
        let text = format!("{QUESTION} Again.");
        let three = self.answered("the message is accepted", maker, thread, &text, None)?;
        self.cites(&three, &since)?;
        self.same(
            "one new tool step, running then completed, with the icon",
            &three.steps(&since, r#" | [(map(.data.id) | unique | length), ([.[] | "\(.data.phase):\(.data.state)"] | join(">")), (map(.data.icon) | unique | join(","))] | join(" ")"#)?,
            &format!("1 start:running>end:completed mcp-server:{own}"),
        );
        let token = self.secrets.ok.clone();
        self.called_once_with("the mock was called once, with the person's token", &token)
    }

    fn detach(&mut self, own: &str, thread: &str) -> Result<()> {
        self.sheet
            .say("== detach: putThreadTools with an empty list");
        let since = self.mark(thread)?;
        let set = self.put("PUT with an empty list", maker, thread, &[], "200")?;
        self.same(
            "  the set after the change is empty",
            &field(&set, ".servers | length")?,
            "0",
        );
        self.reset_journals()?;
        let text = "[mock:own-search] And now?";
        let four = self.answered("the next message is accepted", maker, thread, text, None)?;
        self.same(
            "the log has one tools_detached, of the id",
            &show(
                &four.export,
                &[Arg::Json("since", &since)],
                r#"[.events[] | select(.seq > $since and .kind == "tools_detached") | .data.servers | join(",")] | join(" ")"#,
            )?,
            own,
        );
        self.says_none_is_offered(
            &four.answer(&since)?,
            "the answer says that no search server of their own is offered",
        );
        let requests = self.asked_of_the_model()?;
        self.refused_call(&requests, "the message after the detach")?;
        self.no_calls("the mock was called no more", "0")
    }

    /// The server the guard refuses at the connection; its id.
    fn the_guard(&mut self) -> Result<String> {
        let stranger = self.config.stranger.clone();
        let host = stranger.split(':').next().unwrap_or_default();
        self.sheet.say(format!(
            "== the guard: a name admitted by a *. entry that resolves into the cluster ({host})"
        ));
        let token = self.secrets.guard.clone();
        let made = self.create(
            &format!("createUserToolServer, a server at http://{stranger}/mcp"),
            ["Stranger's search", &stranger, &token],
        )?;
        self.same(
            "  the URL is accepted: connected and ready (a name is judged by the lists, an address at the connection)",
            &field(&made, CONNECTED)?,
            "connected,ready",
        );
        let id = field(&made, ".id")?;
        let picker = self.call(
            "the picker says ready too",
            maker,
            "listToolServers",
            &[],
            "200",
        )?;
        self.same("  ready", &entry(&picker, ".", &id, ".status")?, "ready");
        self.reset_journals()?;
        let thread = uuid()?;
        let guarded = self.answered(
            "a thread created with it attached is accepted (it is ready)",
            maker,
            &thread,
            QUESTION,
            Some(&id),
        )?;
        self.same(
            "the thread says it has the server attached",
            &guarded.attached()?,
            &id,
        );
        self.says_none_is_offered(&guarded.answer("0")?, "the chat answers without the tool: it was not listed, and a model is never offered what a call would be refused");
        self.not_offered(
            &id,
            "the message on the thread with the stranger's server",
            "the model was not offered the stranger's tool",
            &format!(
                "the model was offered {id}__web_search: the guard did not refuse the listing"
            ),
        )?;
        self.same(
            "no tool step in the log (nothing was called)",
            &guarded.steps("0", " | length")?,
            "0",
        );
        let journal = self.sent_to_the_search()?;
        self.same(
            &format!("THE MOCK WAS SENT NOTHING under {host}: no request of any kind, no tool call"),
            &show(
                &journal,
                &[Arg::Text("h", &stranger)],
                r#""\([.requests[] | select(.host == $h)] | length) \([.calls[] | select(.host == $h)] | length)""#,
            )?,
            "0 0",
        );
        self.same(
            "  and nothing the mock was sent carried the credential of that server (its SHA-256 is in no request)",
            &show(
                &journal,
                &[Arg::Text("d", &sha256(token.as_bytes())?)],
                "[.requests[] | select(.token_sha256 == $d)] | length",
            )?,
            "0",
        );
        let list = self
            .said
            .call(&self.people.maker, "listUserToolServers", &[])?
            .body;
        self.same(
            "the refusal changed no state: listUserToolServers",
            &entry(&list, ".servers", &id, CONNECTED)?,
            "connected,ready",
        );
        Ok(id)
    }

    fn not_offered(&mut self, id: &str, what: &str, ok: &str, bad: &str) -> Result<()> {
        let requests = self.asked_of_the_model()?;
        self.model_asked(&requests, what)?;
        let tool = format!("{id}__web_search");
        let names = offered(&requests, 0)?;
        self.sheet
            .check(!names.split(' ').any(|n| n == tool), ok, bad);
        Ok(())
    }

    /// The server whose key the mock does not accept, until it has a new one; its id.
    fn a_wrong_key(&mut self, thread: &str) -> Result<String> {
        self.sheet.say("== a wrong key: the mock answers 401");
        let own = self.config.own.clone();
        let (wrong, new) = (self.secrets.bad.clone(), self.secrets.new.clone());
        let made = self.create(
            &format!("createUserToolServer, a server at http://{own}/mcp whose token the mock does not accept"),
            ["Old key", &own, &wrong],
        )?;
        let id = field(&made, ".id")?;
        self.reset_journals()?;
        let refused = self.answered(
            "a thread created with it attached is accepted (nothing has connected yet)",
            maker,
            &uuid()?,
            QUESTION,
            Some(&id),
        )?;
        self.not_offered(
            &id,
            "the message on the thread with the server whose key is wrong",
            "the model was not offered the tool of a server that answered 401",
            "the model was offered the tool of a server that answered 401",
        )?;
        // The control, in the scripted model's own words.
        self.says_none_is_offered(&refused.answer("0")?, "the chat answers that no search server of its own is offered: the listing of the wrong key left the tool out");
        let journal = self.sent_to_the_search()?;
        self.same(
            "the mock was sent the wrong key (a request that carried it) and journals no call",
            &show(
                &journal,
                &[Arg::Text("d", &sha256(wrong.as_bytes())?)],
                r#"[([.requests[] | select(.token_sha256 == $d)] | length > 0), (.calls | length)] | map(tostring) | join(" ")"#,
            )?,
            "true 0",
        );
        let list = self.call(
            "listUserToolServers: the definition needs the person to sign in again",
            maker,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.same(
            "  needs_reauth, needs_auth, reauthorize",
            &entry(
                &list,
                ".servers",
                &id,
                r#"[.state, .status, .reason] | join(",")"#,
            )?,
            "needs_reauth,needs_auth,reauthorize",
        );
        let picker = self.call(
            "the picker says so too",
            maker,
            "listToolServers",
            &[],
            "200",
        )?;
        self.same(
            "  needs_auth, reauthorize",
            &entry(&picker, ".", &id, r#"[.status, .reason] | join(",")"#)?,
            "needs_auth,reauthorize",
        );
        let refusal = self.put(
            "attaching it is refused: putThreadTools",
            maker,
            thread,
            &[&id],
            "422",
        )?;
        self.same(
            "  with the code tool_server_needs_auth",
            &error_code(&refusal)?,
            "tool_server_needs_auth",
        );
        let secret = made_secret(&new)?;
        let args = [Arg::Text("serverId", &id), Arg::Json("body", &secret)];
        let fixed = self.call(
            "updateUserToolServer, a new key",
            maker,
            "updateUserToolServer",
            &args,
            "200",
        )?;
        self.same(
            "  the server is connected and ready again",
            &field(
                &fixed,
                r#"[.state, .status, .hasCredential] | map(tostring) | join(",")"#,
            )?,
            "connected,ready,true",
        );
        self.put("putThreadTools with it now", maker, thread, &[&id], "200")?;
        let since = self.mark(thread)?;
        self.reset_journals()?;
        let text = "[mock:own-search] [load-first] Who won the football world cup in 2014? With the new key.";
        let five = self.answered("the message is accepted", maker, thread, text, None)?;
        self.cites(&five, &since)?;
        self.called_once_with("the mock was called once, with the NEW token", &new)?;
        self.same(
            "  the step is labelled with the name of that server",
            &five.steps(&since, r#" | map(.data.label) | unique | join(" ")"#)?,
            "Old key · web_search",
        );
        Ok(id)
    }

    fn no_secret(&mut self, place: &str, text: &str) {
        let Secrets {
            ok,
            guard,
            bad,
            new,
        } = &self.secrets;
        let found = held(text, &[ok, guard, bad, new], 14);
        self.sheet.check(
            found.is_empty(),
            &format!("no secret of the run in {place}"),
            &format!(
                "a secret of the run is in {place} (starts: {})",
                found.join(" ")
            ),
        );
    }

    fn no_secret_anywhere(&mut self, guard: &str) -> Result<()> {
        self.sheet
            .say("== no secret anywhere the system keeps or says");
        self.keep_journals()?;
        for listing in ["listUserToolServers", "listToolServers"] {
            self.said.call(&self.people.maker, listing, &[])?;
        }
        let seen = std::mem::take(&mut self.said.seen);
        self.no_secret("any answer of the API, the runs' streams, the exports, the frames and the threads this script read", &seen);
        let journals = std::mem::take(&mut self.journals);
        self.no_secret("the request journal of the model (everything it was sent) and the journal of the mock search", &journals);
        self.the_logs(guard)
    }

    /// The logs are the only place that tells the guard refusing the stranger's server from an alias
    /// that did not resolve, and are searched for the secrets.
    fn the_logs(&mut self, guard: &str) -> Result<()> {
        if let Some(reason) = no_stack(&self.config.docker)? {
            if self.config.docker_required {
                self.sheet.bad(&format!("the logs of the orchestrator and of the chat agent cannot be read, and CI or REQUIRE_DOCKER=1 says they must be ({reason}): the line that tells the guard from an alias that did not resolve, and the search of the logs for secrets, were not made"));
            } else {
                self.sheet.say(format!("skip the logs of the orchestrator and of the chat agent, and why the guard refused: {reason}; the rest was checked all the same (CI=1 or REQUIRE_DOCKER=1 makes this a failure)"));
            }
            return Ok(());
        }
        match log_of_service(&self.config.docker, "orchestrator")? {
            Ok(log) => {
                self.no_secret("the orchestrator's log", &log);
                let refused = log.lines().any(|line| {
                    [guard, "could not be listed", "private-address"]
                        .iter()
                        .all(|word| line.contains(word))
                });
                self.sheet.check(
                    refused,
                    "the orchestrator's log says the stranger's server could not be listed, and that the rule was private-address (the guard, not an unreachable name)",
                    &format!("the orchestrator's log has no line for {guard} 'could not be listed' with the rule private-address (did the name resolve? is the entry *.strangers.test in dev/orchestrator.yaml?)"),
                );
            }
            // A log that cannot be read is not an empty log: nothing would be found in it.
            Err(said) => self.sheet.bad(&format!("docker compose logs orchestrator failed: {}; its log cannot be searched for the secrets or for the line of the guard", head(&said, 200))),
        }
        match log_of_service(&self.config.docker, "chat")? {
            Ok(log) => self.no_secret("the chat agent's log", &log),
            Err(said) => self.sheet.bad(&format!(
                "docker compose logs chat failed: {}; its log cannot be searched for the secrets",
                head(&said, 200)
            )),
        }
        Ok(())
    }

    fn cleaning_up(&mut self, ids: &[String]) -> Result<()> {
        self.sheet.say("== cleaning up");
        for id in ids {
            let args = [Arg::Text("serverId", id)];
            let name = format!("deleteUserToolServer {id}");
            self.call(&name, maker, "deleteUserToolServer", &args, "200")?;
        }
        forget_tool_servers(&mut self.said, &self.people.maker)?;
        let list = self.call(
            "listUserToolServers after",
            maker,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.same(
            "  nothing is left of the person's",
            &field(&list, ".servers | length")?,
            "0",
        );
        Ok(())
    }
}

fn made_secret(secret: &str) -> Result<String> {
    made(&[Arg::Text("s", secret)], "{secret: $s}")
}

/// The names of the functions the model was offered in the request at `index`.
fn offered(requests: &str, index: usize) -> Result<String> {
    show(
        requests,
        &[Arg::Json("i", &index.to_string())],
        r#"[.[$i].tools // [] | .[].function.name] | join(" ")"#,
    )
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, issuer: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("OIDC_URL", issuer),
            ("MOCK_MODEL_URL", base),
            ("MOCK_MCP_SEARCH_URL", base),
            ("AUTH_BEARER", "one token for all"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        let docker = Docker::of(vec!["false".into()]);
        run_with(&env, sheet, docker, |_| Ok(Box::new(())))
    }

    /// A stack whose person may add servers, and that answers the rest with `rest`.
    fn stack(rest: &'static str) -> Result<String> {
        answering(move |_, path| {
            let body = if path == "/token" {
                r#"{"access_token":"t"}"#
            } else if path.ends_with("listAgents") {
                r#"[{"id":"chat"}]"#
            } else if path.ends_with("getMe") {
                r#"{"permissions":[{"permission":"tools.user.add"}]}"#
            } else if path.ends_with("runAgent") {
                "[]"
            } else {
                rest
            };
            (200, body.into())
        })
    }

    #[test]
    fn a_thread_that_cannot_be_read_ends_the_scenario() -> Result<()> {
        let base = stack(r#"{"state":"done","calls":[],"requests":[]}"#)?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &base, &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("FAIL exportThread"), "{:?}", sheet.lines);
        assert!(said("user tools relay e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_ends_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        let issuer = stack("{}")?;
        assert_eq!(scenario(&silent()?, &issuer, &mut Sheet::new())?, 2);
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn a_result_of_the_search_is_no_refused_call() -> Result<()> {
        let base = stack("{}")?;
        let env = Env::of(&[("BASE_URL", &base), ("OIDC_URL", &base)]);
        let mut sheet = Sheet::new();
        let person = signed(&env, &mut sheet, MAKER, MAKER)?;
        let mut scene = Scene {
            config: Config {
                model: base.clone(),
                search: base,
                own: "mock:8080".into(),
                stranger: "mock.test:8080".into(),
                timeout: 1,
                docker: Docker::of(vec!["false".into()]),
                docker_required: true,
            },
            sheet: &mut sheet,
            said: Said::default(),
            people: People {
                maker: person.clone(),
                maker2: person.clone(),
                limited: person,
            },
            secrets: Secrets::new("user-token-")?,
            journals: String::new(),
        };
        let request = |role: &str, text: &str| {
            format!(r#"[{{"messages":[{{"role":"{role}","content":"{text}"}}]}}]"#)
        };
        scene.refused_call(&request("tool", "unknown tool"), "one")?;
        assert!(!scene.sheet.failed);
        scene.refused_call(&request("tool", LINK), "two")?;
        scene.refused_call(&request("user", "hi"), "three")?;
        scene.refused_call("[]", "four")?;
        scene.the_logs("u-1")?;
        let token = scene.secrets.new.clone();
        scene.no_secret("a log", &token);
        let bad = sheet.lines.iter().filter(|l| l.starts_with("FAIL"));
        assert_eq!(bad.count(), 6, "{:?}", sheet.lines);
        Ok(())
    }
}
