//! The MCP servers people add themselves (ADR 0046, slice 4b): createUserToolServer,
//! listUserToolServers, updateUserToolServer, deleteUserToolServer and the listing listToolServers,
//! through the real edge, with the sealed store and the credential broker of the orchestrator over the
//! stack's Postgres. Nothing connects to the person's server here (`dev e2e user-tools-relay` does
//! that): it is the stack's `mock-mcp-search` by its name on the compose network, the one host that
//! `userToolServers.egress` of dev/orchestrator.yaml names.
//!
//! `cargo xtask dev e2e user-tools` needs the `app` profile (`docker compose --profile app up -d
//! --build --wait`) and no agent. The users are those of dev/mock-oidc/users.json:
//! `tool-maker@example.com` and `tool-maker-2@example.com` hold `tools.user.add` (the role
//! `tool-maker` of dev/orchestrator.yaml, the only one that does), `dev@example.com` and
//! `someone-else@example.com` do not.
//!
//! The checks:
//! * the one public path (slice 4c): with NO credential, the OAuth callback with a made-up `state`
//!   answers the orchestrator's fixed 400 page with its headers, while the listing, the other methods
//!   of the callback and every near miss of the path that Caddy's matcher reads as the same path are
//!   401. The matcher is wider than the router, which matches exactly, so a near miss reaches the
//!   orchestrator and is answered by its identity layer, never by the callback;
//! * getMe lists `tools.user.add` for a tool-maker and not for dev or admin;
//! * dev, without the permission: the creation is 403 `forbidden`, the listing 200 and empty;
//! * a tool-maker adds a server that wants nothing, one with a bearer token and one with an API key in
//!   a header; the secret is nowhere in the answers, and the two listings show what they should;
//! * an update: a new name on the listed revision, the old revision again is 409 `stale_revision`, a
//!   new token re-keys, a new URL revokes the credential; what changes nothing is 400;
//! * the guard: a host the allow list does not name, a URL with user information and one with a query
//!   are 400 `url_refused` with the guard's words, never the precise rule;
//! * another person lists none of these, and an id of the first is to them one that never existed;
//! * a person adds eight and the ninth is 409 `too_many_servers`;
//! * AT REST: `user_secrets` holds a sealed row for each credential and neither it nor
//!   `user_tool_servers` contains a secret, and the orchestrator's log contains none and no URL path
//!   (both need docker compose, else they are reported as skipped). The log is what the stack logs by
//!   default: it CANNOT SEE a leak at `debug` or `trace`, which the Rust test
//!   `a_secret_typed_for_a_server_is_in_no_response_no_log_no_event_and_no_definition`
//!   (orchestrator/crates/api/tests/user_tools_secret.rs) covers;
//! * the deletes: 200, 404 the second time, the list empty, the sealed rows gone with their servers.
//!
//! It deletes the servers of the two tool-makers first (an earlier run that was killed), and again at
//! the end. Variables (defaults match compose.yaml on one machine): `BASE_URL`, `EDGE_PORT` (8080),
//! `OIDC_URL`, `MOCK_OIDC_PORT` (8099) and the others of the sign-in, `MOCK_HOST` (mock-mcp-search),
//! `RPC_TIMEOUT` (60).

use anyhow::Result;

use super::docker::Docker;
use super::rpc::{Arg, Reply, Rpc, auth_header, error_code, error_detail};
use super::scene::{
    Said, anonymous, edge, forget_tool_servers, give_up, header, log_of_service, made, no_stack,
    permitted, same, show, tool_server, verdict,
};
use super::{Env, Sheet, head, jq_or, require_tools, uuid};

const CALLBACK: &str = "/api/user-tool-servers/oauth/callback";
const NOT_VALID: &str = "This link is not valid";
const NONE: &str = r#"{"kind":"none"}"#;
const STATE: &str = r#"[.state, .status, .hasCredential] | map(tostring) | join(",")"#;

struct People {
    maker: Rpc,
    maker2: Rpc,
    dev: Rpc,
    admin: Rpc,
    other: Rpc,
}

struct Scene<'a> {
    sheet: &'a mut Sheet,
    said: Said,
    people: People,
    docker: Docker,
    base: String,
    host: String,
    /// The secrets this run plants: none may be found where it must not be.
    secrets: Secrets,
}

struct Secrets {
    bearer: [String; 2],
    key: [String; 2],
    /// A path that is only in one URL.
    path: String,
}

impl Secrets {
    fn new() -> Result<Self> {
        let stamp = uuid()?;
        let secret = |kind: &str, n: &str| format!("SENTINEL-{kind}-{stamp}-{n}");
        Ok(Self {
            bearer: [secret("bearer", "aaaa"), secret("bearer", "bbbb")],
            key: [secret("apikey", "cccc"), secret("apikey", "dddd")],
            path: format!("SENTINEL-path-{stamp}"),
        })
    }

    fn all(&self) -> impl Iterator<Item = &String> {
        self.bearer.iter().chain(&self.key)
    }

    /// `1` when the text holds one of them, else `0`.
    fn found(&self, text: &str) -> &'static str {
        if self.all().any(|s| text.contains(s.as_str())) {
            "1"
        } else {
            "0"
        }
    }
}

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, sheet, Docker::of(vec!["docker".into()]))
}

fn run_with(env: &Env, sheet: &mut Sheet, docker: Docker) -> Result<i32> {
    let body = body(env, sheet, docker);
    verdict(sheet, body, "user tools e2e")
}

/// The stack as `email`, or the end of the scenario at a FAIL line.
pub(super) fn signed(env: &Env, sheet: &mut Sheet, email: &str, whom: &str) -> Result<Rpc> {
    match auth_header(env, email) {
        Ok(auth) => Rpc::new(env, &edge(env), auth),
        Err(why) => {
            eprintln!("{why:#}");
            let default = format!("http://127.0.0.1:{}", env.or("MOCK_OIDC_PORT", "8099"));
            let what = format!(
                "a token for {whom} from the mock issuer (is mock-oidc up? OIDC_URL={})",
                env.or("OIDC_URL", &default)
            );
            give_up(sheet, &what)
        }
    }
}

fn body(env: &Env, sheet: &mut Sheet, docker: Docker) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let mut person = |email: &str| signed(env, sheet, email, email);
    let people = People {
        maker: person("tool-maker@example.com")?,
        maker2: person("tool-maker-2@example.com")?,
        dev: person("dev@example.com")?,
        admin: person("admin@example.com")?,
        other: person("someone-else@example.com")?,
    };
    sheet.ok("the mock issuer gave a token to each of the five users");
    let mut scene = Scene {
        sheet,
        said: Said::default(),
        people,
        docker,
        base: edge(env),
        host: env.or("MOCK_HOST", "mock-mcp-search"),
        secrets: Secrets::new()?,
    };
    scene.clean()?;
    scene.who_holds_the_permission()?;
    scene.the_public_path()?;
    scene.without_the_permission()?;
    let ids = scene.three_servers()?;
    scene.reading_them()?;
    scene.changing_them(&ids)?;
    scene.the_guard()?;
    scene.another_person(&ids)?;
    scene.at_rest()?;
    scene.the_limit()?;
    scene.deleting_them(&ids)?;
    let found = scene.secrets.found(&scene.said.seen);
    scene.same("no response of this script held a secret", found, "0");
    Ok(())
}

struct Ids {
    none: String,
    bearer: String,
    key: String,
}

/// What `program` makes of a body, `unreadable` when it is not one.
fn field(body: &str, program: &str) -> Result<String> {
    jq_or(program, body, "unreadable")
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
        let reply = self.asked(who, procedure, args)?;
        self.same(name, &reply.status, want);
        Ok(reply.body)
    }

    fn asked(&mut self, who: fn(&People) -> &Rpc, procedure: &str, args: &[Arg]) -> Result<Reply> {
        self.said.call(who(&self.people), procedure, args)
    }

    fn field(&mut self, name: &str, body: &str, program: &str, want: &str) -> Result<()> {
        self.same(name, &field(body, program)?, want);
        Ok(())
    }

    fn create(
        &mut self,
        name: &str,
        who: fn(&People) -> &Rpc,
        body: &str,
        want: &str,
    ) -> Result<String> {
        let args = [Arg::Json("body", body)];
        self.call(name, who, "createUserToolServer", &args, want)
    }

    fn update(
        &mut self,
        name: &str,
        who: fn(&People) -> &Rpc,
        id: &str,
        body: &str,
        want: &str,
    ) -> Result<String> {
        let args = [Arg::Text("serverId", id), Arg::Json("body", body)];
        self.call(name, who, "updateUserToolServer", &args, want)
    }

    fn delete(&mut self, name: &str, who: fn(&People) -> &Rpc, id: &str, want: &str) -> Result<()> {
        let args = [Arg::Text("serverId", id)];
        self.call(name, who, "deleteUserToolServer", &args, want)?;
        Ok(())
    }

    fn url(&self) -> String {
        format!("http://{}:8080/mcp", self.host)
    }

    /// Whatever an earlier run left of the two tool-makers.
    fn clean(&mut self) -> Result<()> {
        forget_tool_servers(&mut self.said, &self.people.maker)?;
        forget_tool_servers(&mut self.said, &self.people.maker2)
    }

    fn who_holds_the_permission(&mut self) -> Result<()> {
        let me = self.call("getMe as a tool-maker", maker, "getMe", &[], "200")?;
        let (holds, all) = permitted(&me, "tools.user.add")?;
        self.sheet.check(
            holds,
            "a tool-maker holds tools.user.add",
            &format!("a tool-maker lacks tools.user.add: {all}"),
        );
        let me = self.call("getMe as dev", dev, "getMe", &[], "200")?;
        let (holds, all) = permitted(&me, "tools.user.add")?;
        self.sheet.check(
            !holds,
            "dev does not hold tools.user.add",
            &format!("dev holds tools.user.add: {all}"),
        );
        let me = self.call("getMe as admin", |p| &p.admin, "getMe", &[], "200")?;
        let (holds, all) = permitted(&me, "tools.user.add")?;
        self.sheet.check(
            !holds,
            "admin does not hold tools.user.add (it implies nothing)",
            &format!("admin holds tools.user.add (it does not imply it): {all}"),
        );
        Ok(())
    }

    /// The browser that comes back from an authorization server has no session, so the edge lets this
    /// path through with no sign-in (`@oauthCallback` of dev/Caddyfile, GET only), and nothing else.
    fn the_public_path(&mut self) -> Result<()> {
        let state = format!("{:032}", std::process::id());
        let path = format!("{CALLBACK}?state={state}");
        let page = anonymous(&self.base, "GET", &path, &[])?;
        self.same(
            "GET the OAuth callback with no credential, a state nobody began",
            &page.status,
            "400",
        );
        for (name, want) in [
            (
                "Content-Security-Policy",
                "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
            ),
            ("Referrer-Policy", "no-referrer"),
            ("Cache-Control", "no-store"),
            ("X-Frame-Options", "DENY"),
            ("X-Content-Type-Options", "nosniff"),
        ] {
            self.same(&format!("  {name}"), header(&page.headers, name), want);
        }
        let kind = header(&page.headers, "content-type");
        self.sheet.check(
            kind.starts_with("text/html"),
            "  it is a page",
            &format!("  the content type is {kind}"),
        );
        self.sheet.check(
            page.body.contains(NOT_VALID),
            "  the page says the link is not valid",
            &format!("  the page is not the fixed one: {}", head(&page.body, 200)),
        );
        self.sheet.check(
            !page.body.contains(&state),
            "  the page repeats nothing of the request",
            "  the page repeats the state",
        );
        let nobody = self.people.maker.sending("X-No-Credential: none");
        let listing = self.said.call(&nobody, "listUserToolServers", &[])?;
        self.same(
            "listUserToolServers with no credential",
            &listing.status,
            "401",
        );
        let other = anonymous(&self.base, "GET", &format!("{CALLBACK}x"), &[])?;
        self.same(
            &format!("GET {CALLBACK}x with no credential"),
            &other.status,
            "401",
        );
        for method in ["HEAD", "POST", "PUT", "DELETE"] {
            let answer = anonymous(&self.base, method, &path, &[])?;
            self.same(
                &format!("{method} of the OAuth callback with no credential"),
                &answer.status,
                "401",
            );
        }
        // What Caddy's matcher reads as the callback and the router does not, and a trailing slash.
        for near in [
            "/API/user-tool-servers/oauth/callback",
            "/api/USER-tool-servers/oauth/Callback",
            "//api/user-tool-servers/oauth/callback",
            "/api//user-tool-servers/oauth/callback",
            "/api/user-tool-servers/oauth%2Fcallback",
            "/api/user-tool-servers/oauth%2fcallback",
            "/api/user-tool-servers/oauth/../oauth/callback",
            "/api/./user-tool-servers/oauth/callback",
            "/api/user-tool-servers/oauth/callback/",
        ] {
            let answer = anonymous(
                &self.base,
                "GET",
                &format!("{near}?state={state}"),
                &["--path-as-is"],
            )?;
            self.same(
                &format!("GET {near} with no credential, a state nobody began"),
                &answer.status,
                "401",
            );
            if answer.body.contains(NOT_VALID) {
                self.sheet.bad("  it reached the callback");
            }
        }
        Ok(())
    }

    fn without_the_permission(&mut self) -> Result<()> {
        let server = tool_server("nope", &self.url(), NONE, None)?;
        let refusal = self.create("dev: createUserToolServer", dev, &server, "403")?;
        self.same(
            "dev: the refusal is forbidden",
            &error_code(&refusal)?,
            "forbidden",
        );
        let list = self.call(
            "dev: listUserToolServers",
            dev,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.field(
            "dev: the list is empty, the limit is 8",
            &list,
            r#"[(.servers | length), .limit] | join(",")"#,
            "0,8",
        )?;
        self.field(
            "dev: the kinds the deployment takes",
            &list,
            r#".kinds | join(",")"#,
            "none,bearer,api_key,oauth2",
        )
    }

    fn three_servers(&mut self) -> Result<Ids> {
        let url = self.url();
        let body = tool_server("Plain docs", &url, NONE, None)?;
        let made = self.create(
            "createUserToolServer, a server that wants nothing",
            maker,
            &body,
            "200",
        )?;
        self.field(
            "  it is connected and ready, and it is theirs",
            &made,
            r#"[.state, .status, .own, .hasCredential, .auth.kind] | map(tostring) | join(",")"#,
            "connected,ready,true,false,none",
        )?;
        let none = field(&made, ".id")?;
        self.sheet.check(
            is_id(&none),
            &format!("  its id is u- and ten characters: {none}"),
            &format!("  its id is {none}"),
        );

        let token = self.secrets.bearer[0].clone();
        let private = format!("http://{}:8080/{}/mcp", self.host, self.secrets.path);
        let body = tool_server("GitHub", &private, r#"{"kind":"bearer"}"#, Some(&token))?;
        let made = self.create(
            "createUserToolServer, a server with a bearer token",
            maker,
            &body,
            "200",
        )?;
        self.field(
            "  it is connected, ready and holds a credential",
            &made,
            r#"[.state, .status, .hasCredential, .auth.kind] | map(tostring) | join(",")"#,
            "connected,ready,true,bearer",
        )?;
        let bearer = field(&made, ".id")?;
        self.same(
            "  the answer does not carry the token",
            holding(&made, &token),
            "0",
        );

        let key = self.secrets.key[0].clone();
        let auth = r#"{"kind":"api_key","header":"X-Api-Key"}"#;
        let body = tool_server("Search", &url, auth, Some(&key))?;
        let made = self.create(
            "createUserToolServer, a server with an API key in a header",
            maker,
            &body,
            "200",
        )?;
        self.field(
            "  it names its header and holds a credential",
            &made,
            r#"[.state, .hasCredential, .auth.kind, .auth.header] | map(tostring) | join(",")"#,
            "connected,true,api_key,X-Api-Key",
        )?;
        let key = field(&made, ".id")?;
        Ok(Ids { none, bearer, key })
    }

    fn reading_them(&mut self) -> Result<()> {
        let list = self.call(
            "listUserToolServers",
            maker,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.field(
            "  the three, by name",
            &list,
            r#"[.servers[].name] | join(",")"#,
            "GitHub,Plain docs,Search",
        )?;
        self.field(
            "  each with its kind, state and a revision",
            &list,
            r#"[.servers[] | [.auth.kind, .state, (.revision | test("^[0-9]+$") | tostring)] | join(":")] | join(",")"#,
            "bearer:connected:true,none:connected:true,api_key:connected:true",
        )?;
        self.field(
            "  a header name is shown, a secret is not",
            &list,
            "[.servers[] | (.secret != null)] | any | tostring",
            "false",
        )?;
        let picker = self.call("listToolServers", maker, "listToolServers", &[], "200")?;
        self.field(
            "  the deployment's server comes first, as it always did",
            &picker,
            r#".[0] | [.id, (.own != null), (.status != null)] | map(tostring) | join(",")"#,
            "websearch,false,false",
        )?;
        self.field(
            "  then the three of the person, each ready and theirs",
            &picker,
            r#"[.[1:][] | [.name, (.own | tostring), .status] | join(":")] | join(",")"#,
            "GitHub:true:ready,Plain docs:true:ready,Search:true:ready",
        )?;
        self.field(
            "  the picker shows no URL, kind, header, state or revision of them",
            &picker,
            "[.[1:][] | (.url != null) or (.auth != null) or (.state != null) or (.revision != null)] | any | tostring",
            "false",
        )?;
        let picker = self.call(
            "another user's picker has only the deployment's",
            dev,
            "listToolServers",
            &[],
            "200",
        )?;
        self.field("  one server", &picker, "length", "1")
    }

    fn changing_them(&mut self, ids: &Ids) -> Result<()> {
        let list = self.asked(maker, "listUserToolServers", &[])?.body;
        let revision = show(
            &list,
            &[Arg::Text("id", &ids.none)],
            ".servers[] | select(.id == $id) | .revision",
        )?;
        let renamed = |name: &str| {
            let args = [Arg::Text("name", name), Arg::Text("rev", &revision)];
            made(&args, "{name: $name, revision: $rev}")
        };
        let secret = |value: &str| made(&[Arg::Text("s", value)], "{secret: $s}");
        let body = self.update(
            "PATCH a new name, on the revision the listing gave",
            maker,
            &ids.none,
            &renamed("Docs")?,
            "200",
        )?;
        let got = show(
            &body,
            &[Arg::Text("rev", &revision)],
            r#"[.name, (.revision != $rev | tostring)] | join(",")"#,
        )?;
        self.same("  the name changed, the revision too", &got, "Docs,true");
        let body = self.update(
            "PATCH on the old revision again",
            maker,
            &ids.none,
            &renamed("Again")?,
            "409",
        )?;
        self.same("  is stale_revision", &error_code(&body)?, "stale_revision");
        let token = secret(&self.secrets.bearer[1])?;
        let body = self.update(
            "PATCH a new token (re-keying) of the bearer server",
            maker,
            &ids.bearer,
            &token,
            "200",
        )?;
        self.field(
            "  it is connected still",
            &body,
            STATE,
            "connected,ready,true",
        )?;
        let elsewhere = format!(r#"{{"url":"http://{}:8080/other"}}"#, self.host);
        let body = self.update(
            "PATCH a new URL of the API key server: the key was for the old one",
            maker,
            &ids.key,
            &elsewhere,
            "200",
        )?;
        self.field(
            "  it is added again, wants a key, holds none",
            &body,
            r#"[.state, .status, .reason, .hasCredential] | map(tostring) | join(",")"#,
            "added,needs_auth,not_connected,false",
        )?;
        let picker = self.call("  the picker says so", maker, "listToolServers", &[], "200")?;
        self.field(
            "  with the reason",
            &picker,
            r#"[.[] | select(.name == "Search") | .status, .reason] | join(",")"#,
            "needs_auth,not_connected",
        )?;
        let key = secret(&self.secrets.key[1])?;
        let body = self.update("PATCH a new key with it", maker, &ids.key, &key, "200")?;
        self.field(
            "  it is connected again",
            &body,
            STATE,
            "connected,ready,true",
        )?;
        self.update(
            "PATCH with nothing to change",
            maker,
            &ids.none,
            "{}",
            "400",
        )?;
        self.update(
            "PATCH with an unknown member",
            maker,
            &ids.none,
            r#"{"nam":"x"}"#,
            "400",
        )?;
        let first = self.secrets.bearer[0].clone();
        let body = self.update(
            "PATCH a secret for a server that wants none",
            maker,
            &ids.none,
            &secret(&first)?,
            "400",
        )?;
        self.same("  the 400 does not quote it", holding(&body, &first), "0");
        Ok(())
    }

    /// Each is a 400 `url_refused` whose words are the guard's public reason.
    fn the_guard(&mut self) -> Result<()> {
        let host = self.host.clone();
        for (what, url) in [
            (
                "a host the allow list does not name",
                "https://example.com/mcp".to_string(),
            ),
            (
                "the cloud's metadata address",
                "http://169.254.169.254/latest".to_string(),
            ),
            (
                "a URL with user information",
                format!("http://user:pw@{host}:8080/mcp"),
            ),
            (
                "a URL with a query",
                format!("http://{host}:8080/mcp?key=1"),
            ),
        ] {
            let server = tool_server("x", &url, NONE, None)?;
            let name = format!("createUserToolServer {what}");
            let refusal = self.create(&name, maker, &server, "400")?;
            self.same("  is url_refused", &error_code(&refusal)?, "url_refused");
            let reason = error_detail(&refusal)?;
            let rules = ["private-address", "no-address", "deny-list", "allow-list"];
            if rules.iter().any(|rule| reason.contains(rule)) {
                self.sheet
                    .bad(&format!("  the answer names the precise rule: {reason}"));
            } else {
                self.sheet.check(
                    !reason.is_empty(),
                    &format!("  with a reason for a person: {reason}"),
                    "  the answer has no reason",
                );
            }
        }
        Ok(())
    }

    fn another_person(&mut self, ids: &Ids) -> Result<()> {
        let mine = r#"{"name":"mine"}"#;
        let list = self.call(
            "tool-maker-2: listUserToolServers",
            maker2,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.field(
            "  lists none of the first's",
            &list,
            ".servers | length",
            "0",
        )?;
        let picker = self.asked(maker2, "listToolServers", &[])?.body;
        self.field(
            "  and the picker has only the deployment's",
            &picker,
            "length",
            "1",
        )?;
        let theirs = self.update(
            "tool-maker-2: PATCH an id of the first's",
            maker2,
            &ids.bearer,
            mine,
            "404",
        )?;
        self.delete(
            "tool-maker-2: DELETE an id of the first's",
            maker2,
            &ids.bearer,
            "404",
        )?;
        let nobodys = self.update(
            "tool-maker-2: PATCH an id that never existed",
            maker2,
            "u-0000000000",
            mine,
            "404",
        )?;
        self.same(
            "  is the same answer",
            &error_detail(&nobodys)?,
            &error_detail(&theirs)?,
        );
        self.update(
            "someone-else (no permission): PATCH is refused for the permission",
            |p| &p.other,
            &ids.bearer,
            mine,
            "403",
        )?;
        self.delete(
            "someone-else: DELETE of an id of the first's",
            |p| &p.other,
            &ids.bearer,
            "404",
        )?;
        self.delete("dev: DELETE of an id of the first's", dev, &ids.key, "404")?;
        let list = self.call(
            "the first's servers are as they were",
            maker,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.field("  three", &list, ".servers | length", "3")
    }

    /// One unaligned result of the stack's Postgres; nothing when it was not answered.
    fn sql(&self, query: &str) -> Result<Option<String>> {
        let out = self.docker.app(&[
            "exec", "-T", "postgres", "psql", "-U", "postgres", "-d", "orch", "-At", "-c", query,
        ])?;
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Ok(out.status.success().then_some(text))
    }

    fn at_rest(&mut self) -> Result<()> {
        if no_stack(&self.docker)?.is_some() {
            self.sheet.say("skip AT REST and the log: docker compose is not available here, or the stack is not its project; the responses were checked all the same");
            return Ok(());
        }
        let sealed = self.sql("select count(*) from user_secrets")?;
        match sealed.and_then(|n| n.parse::<u64>().ok()) {
            None => self
                .sheet
                .bad("the table user_secrets cannot be read from the compose postgres"),
            Some(n) => self.sheet.check(
                n >= 2,
                &format!("AT REST: user_secrets holds {n} sealed rows (a credential each of the bearer and the API key servers)"),
                &format!("AT REST: user_secrets holds {n} rows, want at least 2"),
            ),
        }
        let rows = self.sql(
            "select t::text from user_secrets t union all select t::text from user_tool_servers t",
        )?;
        // Tables that cannot be read were not searched.
        let found = rows.map_or("unreadable", |rows| self.secrets.found(&rows));
        self.same(
            "AT REST: no secret is in user_secrets or user_tool_servers",
            found,
            "0",
        );
        let log = log_of_service(&self.docker, "orchestrator")?;
        let log = log.unwrap_or_else(|said| said);
        let found = if log.contains(&self.secrets.path) {
            "1"
        } else {
            self.secrets.found(&log)
        };
        self.same(
            "the orchestrator's log has no secret and no URL path",
            found,
            "0",
        );
        if log.contains("u-") {
            self.sheet
                .ok("  (the log does name the servers, by their ids, so it was read)");
        } else {
            self.sheet
                .say("skip   the log names no server; the check above may have read nothing");
        }
        Ok(())
    }

    fn the_limit(&mut self) -> Result<()> {
        let list = self.asked(maker, "listUserToolServers", &[])?.body;
        let url = self.url();
        // A list that cannot be read is filled from nothing: the ninth is then refused all the same.
        let held: u64 = field(&list, ".servers | length")?.parse().unwrap_or(0);
        for n in held..8 {
            let server = tool_server(&format!("filler {n}"), &url, NONE, None)?;
            let args = [Arg::Json("body", &server)];
            let status = self.asked(maker, "createUserToolServer", &args)?.status;
            if status != "200" {
                self.sheet
                    .bad(&format!("adding a server up to the limit: got {status}"));
                break;
            }
        }
        let ninth = tool_server("ninth", &url, NONE, None)?;
        let refusal = self.create("the ninth server", maker, &ninth, "409")?;
        self.same(
            "  is too_many_servers",
            &error_code(&refusal)?,
            "too_many_servers",
        );
        let twos = tool_server("two's", &url, NONE, None)?;
        self.create("tool-maker-2 has places of their own", maker2, &twos, "200")?;
        Ok(())
    }

    fn deleting_them(&mut self, ids: &Ids) -> Result<()> {
        self.delete("DELETE the bearer server", maker, &ids.bearer, "200")?;
        self.delete("DELETE it again", maker, &ids.bearer, "404")?;
        self.delete("DELETE the API key server", maker, &ids.key, "200")?;
        self.clean()?;
        let list = self.call(
            "listUserToolServers after",
            maker,
            "listUserToolServers",
            &[],
            "200",
        )?;
        self.field(
            "  nothing is left of the first's",
            &list,
            ".servers | length",
            "0",
        )?;
        if no_stack(&self.docker)?.is_none() {
            let rows = self.sql("select count(*) from user_secrets")?;
            self.same(
                "AT REST: the sealed rows went with their servers",
                rows.as_deref().unwrap_or("unreadable"),
                "0",
            );
        }
        Ok(())
    }
}

fn maker(people: &People) -> &Rpc {
    &people.maker
}

fn maker2(people: &People) -> &Rpc {
    &people.maker2
}

fn dev(people: &People) -> &Rpc {
    &people.dev
}

/// `u-` and ten characters.
pub(super) fn is_id(id: &str) -> bool {
    id.strip_prefix("u-")
        .is_some_and(|rest| rest.chars().count() == 10)
}

/// How many lines of `text` hold `secret`, as `grep -c` said of a body of one line.
fn holding(text: &str, secret: &str) -> &'static str {
    if text.contains(secret) { "1" } else { "0" }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::testing::{answering, silent};
    use super::*;

    fn scenario(base: &str, oidc: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[("BASE_URL", base), ("OIDC_URL", oidc), ("RPC_TIMEOUT", "1")]);
        run_with(&env, sheet, Docker::of(vec!["false".into()]))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, _| (200, r#"{"access_token":"t"}"#.into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &base, &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("FAIL the ninth server: got '200', want '409'"));
        assert!(said("skip AT REST and the log"));
        assert!(said("user tools e2e FAILED"));
        Ok(())
    }

    #[test]
    fn an_issuer_that_refuses_ends_the_scenario() -> Result<()> {
        let base = answering(|_, _| (400, "{}".into()))?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &base, &mut sheet)?, 1);
        assert_eq!(sheet.lines.len(), 2, "{:?}", sheet.lines);
        Ok(())
    }

    #[test]
    fn a_path_that_never_answers_ends_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        let issuer = answering(|_, _| (200, r#"{"access_token":"t"}"#.into()))?;
        let env = Env::of(&[
            ("BASE_URL", &silent()?),
            ("OIDC_URL", &issuer),
            ("RPC_TIMEOUT", "1"),
        ]);
        let mut sheet = Sheet::new();
        let person = signed(&env, &mut sheet, "a@example.com", "a")?;
        let reply = Said::default().call(&person, "getMe", &[])?;
        assert_eq!(reply.status, "000");
        assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
        Ok(())
    }

    #[test]
    fn an_id_is_u_and_ten_characters() {
        assert!(is_id("u-0123456789"));
        assert!(!is_id("u-012345678"));
        assert!(!is_id("unreadable"));
    }
}
