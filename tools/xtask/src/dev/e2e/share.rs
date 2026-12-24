//! Sharing a thread by a revocable link, through the real edge (ADR 0040, sections 6 to 10 and 13):
//! the owner shares a thread, another signed-in person and anybody at all read it by the link, none of
//! them can write, the deployment's cap narrows every link at once, a revoked link is a 404 and ends
//! the streams open on it, a fork is private, and the edge lets through exactly the public link.
//!
//! `cargo xtask dev e2e share` needs the `app` profile (`docker compose --profile app up -d --build
//! --wait`). The thread is one of `researcher`: it ends `done` with a tool step, `Web search`, that has
//! an input and an output, which a public reader must not be given. Everything goes through the edge
//! (dev/Caddyfile, a real oauth2-proxy), and the anonymous requests carry no credential at all.
//!
//! THE CAP. The stack runs `sharing.mode: internal` (dev/orchestrator.yaml). A public link needs
//! `public`, and no variable changes one key of the file (ADR 0034), so the scenario restarts the
//! orchestrator, and only it, on a copy of the file in which that one line says `public` (a compose
//! override: no build, and the state is in Postgres), then on the stack's own file again. However the
//! scenario ends, a process of its own puts the orchestrator back and takes the link down. The stack
//! is the offline one: a restart would drop the override of `compose.live.yaml` or of the others. It
//! exits 77, a skip, where there is no `docker compose` or no orchestrator in this project.
//!
//! The checks:
//! * AT THE CAP `internal`:
//!   - the owner shares the thread (a link `/s/<token>` of 43 characters); the log has the
//!     `thread_shared` event and the export holds no token; `rotateThreadShare` kills the old link;
//!   - another signed-in user reads it: the view has only the reader's keys, no owner and no e-mail,
//!     but the agent's display name (which an anonymous reader is not given); the stream replays the
//!     thread with the person's message sent by "the owner" and the step with its input and output, and
//!     ends with a cursor, the view's `lastSeq`; a guess and forged identity headers are the same 404;
//!   - ANY WRITE BY THEM IS REFUSED, the thread is not theirs by its id, and it is as it was;
//!   - sharing as `public` is 409 `over_cap`, and the link of an `internal` thread is a 404 on the
//!     public procedures, at the orchestrator and not at the edge;
//!   - REVOCATION: the stream open on the link ENDS by itself, the link is a 404 for everybody, and a
//!     revoked link never comes back;
//! * THE EDGE, for anonymous requests, with a link that exists: pages are sent to sign in, every
//!   procedure of the signed-in schema is 401, and what is made to look like the public prefix (`..`,
//!   encoded or not, another case, a doubled slash) is 401 or 404, never the thread; the page
//!   `/s/<token>` and the web's files answer with no sign-in, with `Referrer-Policy: same-origin`;
//! * AT THE CAP `public`: the link stays THE SAME; an anonymous reader has the thread with the step's
//!   LABEL and no input, output or detail, no e-mail anywhere and the agent's id and not its name; the
//!   owner's own bearer changes nothing there; A FORK IS PRIVATE; REVOCATION ends an anonymous stream;
//! * WITH THE CAP BACK AT `internal`: a link that was made `public` is a 404 for the public and is
//!   served as `internal` to a signed-in reader; nothing was rewritten.
//!
//! What it cannot assert: that the EDGE strips `Authorization` and `X-Auth-Request-Email` from the
//! public routes is `cargo xtask chart render-check`; the limits of the public routes are the Rust
//! tests of `orch-api`; the page in a browser is `web/e2e`.
//!
//! It leaves one thread (private again) and its fork. If the cap is left at `public` all the same:
//! `docker compose --profile app up -d --no-build --no-deps orchestrator`. Variables (defaults match
//! compose.yaml on one machine): `BASE_URL`, `EDGE_PORT` (8080), `AUTH_EMAIL` (dev@example.com, the
//! owner), `OTHER_EMAIL` (someone-else@example.com), `AGENT_ID` (researcher), `ORCH_CONFIG`
//! (dev/orchestrator.yaml), `TIMEOUT` (120, the seconds to wait for a thread to stop, and the longest a
//! stream may stay open), `RPC_TIMEOUT` (60).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};

use super::rpc::{Arg, Pending, Reply, Rpc, auth_header, error_code, frames_code};
use super::scene::{
    Anonymous, anonymous, edge, events, give_up, header, holds, made, show, state, stop, verdict,
};
use super::sub::{Compose, OVERRIDE, RESTART_NEEDED};
use super::tidy::{Watch, watched};
use super::{Env, Sheet, head, jq, jqr, listed_agents, require_tools, run_message, uuid};
use crate::util::{TempDir, root};

const EMAIL: &str = "dev@example.com";
/// The file of the work directory that names the thread whose link is to be taken down.
const THREAD: &str = "thread";
const INTERNAL: &str = r#"{"visibility":"internal"}"#;
const PUBLIC: &str = r#"{"visibility":"public"}"#;
/// A link nobody was given.
const GUESS: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const NO_TOKEN: &str = "Authorization: Bearer not-a-token";
const TOKEN: &str = r#".url // empty | sub("^.*/s/"; "")"#;
const SHARED: &str = "(.share != null)";
const STEPS: &str =
    r#".[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.step") | .content"#;

pub(super) fn run(env: &Env, sheet: &mut Sheet) -> Result<i32> {
    let docker = vec!["docker".into()];
    run_with(env, sheet, docker, watched, Duration::from_secs(1))
}

fn run_with(
    env: &Env,
    sheet: &mut Sheet,
    docker: Vec<String>,
    watch: Watch,
    second: Duration,
) -> Result<i32> {
    let body = body(env, sheet, docker, watch, second);
    verdict(sheet, body, "share e2e")
}

/// Puts the orchestrator back on the stack's own file and takes the link of the thread down, once the
/// scenario has ended.
pub(super) fn tidy(env: &Env, dir: &Path) -> Result<()> {
    Compose {
        program: vec!["docker".into()],
        root: root(),
        dir: dir.to_path_buf(),
    }
    .restore();
    if let Ok(thread) = std::fs::read_to_string(dir.join(THREAD)) {
        let auth = auth_header(env, &env.or("AUTH_EMAIL", EMAIL))?;
        let owner = Rpc::new(env, &edge(env), auth)?.within(20);
        // It may be private already.
        owner.status("unshareThread", &[Arg::Text("threadId", &thread)])?;
    }
    std::fs::remove_dir_all(dir).with_context(|| format!("remove {}", dir.display()))
}

/// Who reads a stream.
#[derive(Clone, Copy, PartialEq)]
enum Reader {
    Owner,
    Internal,
    Public,
}

struct Scene<'a> {
    sheet: &'a mut Sheet,
    compose: Compose,
    owner: Rpc,
    other: Rpc,
    /// Nobody, at the signed-in schema and at the public one.
    nobody: Rpc,
    public: Rpc,
    base: String,
    email: String,
    agent: String,
    /// The agent's name in the owner's list.
    agent_name: String,
    thread: String,
    /// The body of the one 404 every cause has.
    not_found: String,
    timeout: u64,
    second: Duration,
}

/// The copy of the stack's file that says `public`: exactly one line differs, or the file is not the
/// one this scenario knows.
fn at_public(config: &str) -> Option<String> {
    let mut lines: Vec<&str> = config.lines().collect();
    let section = lines.iter().position(|line| *line == "sharing:")?;
    let mode = lines[section..]
        .iter()
        .position(|line| *line == "  mode: internal")?;
    lines[section + mode] = "  mode: public";
    Some(lines.join("\n") + "\n")
}

fn body(
    env: &Env,
    sheet: &mut Sheet,
    docker: Vec<String>,
    watch: Watch,
    second: Duration,
) -> Result<()> {
    require_tools(&["curl", "jq"])?;
    let mut compose = Compose {
        program: docker,
        root: root(),
        dir: PathBuf::new(),
    };
    if !compose.available() {
        return stop(
            77,
            "SKIP  docker compose is not available here: this scenario restarts the orchestrator at two caps.",
        );
    }
    let email = env.or("AUTH_EMAIL", EMAIL);
    let base = edge(env);
    let owner = Rpc::new(env, &base, auth_header(env, &email)?)?;
    let other = env.or("OTHER_EMAIL", "someone-else@example.com");
    let other = owner.sending(&auth_header(env, &other)?);
    if compose
        .run(false, &["ps", "-q", "orchestrator"])?
        .stdout
        .is_empty()
    {
        return stop(
            77,
            "SKIP  the orchestrator is not a service of this compose project (start it: docker compose --profile app up -d --build --wait).",
        );
    }
    let agent = env.or("AGENT_ID", "researcher");
    let agents = listed_agents(&owner)?;
    if !agents.split(' ').any(|a| a == agent) {
        let listed = if agents.is_empty() { "none" } else { &agents };
        return stop(
            2,
            &format!(
                "the agent '{agent}' is not listed by listAgents (it lists: {listed}): is this the app profile of compose.yaml, with dev/agents.yaml?"
            ),
        );
    }
    let me = owner.call("getMe", &[])?.body;
    let cap = jqr(r#".sharing // "disabled""#, &me)?;
    if cap != "internal" {
        return stop(
            2,
            &format!(
                "the stack's cap is '{cap}' (getMe), the scenario starts at 'internal' (sharing.mode of dev/orchestrator.yaml). If an earlier run left it at 'public': docker compose --profile app up -d --no-build --no-deps orchestrator"
            ),
        );
    }

    let dir = TempDir::new("share")?;
    write_the_override(env, dir.path())?;
    compose.dir = dir.path().to_path_buf();
    // Declared after `dir`, so dropped before it: the stack is restored while the files are there.
    let _tidied = watch(&["share", &dir.path().display().to_string()])?;
    let mut scene = Scene {
        sheet,
        compose,
        nobody: owner.sending(""),
        public: owner.public(),
        owner,
        other,
        base,
        email,
        agent,
        agent_name: String::new(),
        thread: uuid()?,
        not_found: String::new(),
        timeout: env.seconds("TIMEOUT", 120)?,
        second,
    };
    scene.a_thread_to_share()?;
    let first = scene.the_owner_shares()?;
    scene.the_one_404(&first)?;
    scene.nothing_else_at_the_edge(&first)?;
    scene.no_write(&first)?;
    let second = scene.a_new_link(&first)?;
    let third = scene.a_revocation(&first, &second)?;
    scene.the_cap_public(&third)?;
    scene.an_anonymous_reader(&third)?;
    let fork = scene.a_fork_is_private(&third)?;
    scene.a_public_revocation(&third, &fork)?;
    scene.the_cap_back()
}

/// The configuration at the cap `public`, and the compose override that mounts it where the stack's
/// own file is. The orchestrator's container does not run as this user.
fn write_the_override(env: &Env, dir: &Path) -> Result<()> {
    let config = env
        .get("ORCH_CONFIG")
        .map_or_else(|| root().join("dev/orchestrator.yaml"), PathBuf::from);
    let text =
        std::fs::read_to_string(&config).with_context(|| format!("read {}", config.display()))?;
    let Some(copy) = at_public(&text) else {
        return stop(
            2,
            &format!(
                "{} has no 'sharing:' section with the line '  mode: internal' (ORCH_CONFIG): the copy with the cap 'public' cannot be made",
                config.display()
            ),
        );
    };
    let file = dir.join("orchestrator.public.yaml");
    std::fs::write(&file, copy)?;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755))?;
    let text = format!(
        "# Generated by `dev e2e share`: the orchestrator's configuration at the cap `public`.\nservices:\n  orchestrator:\n    volumes:\n      - \"{}:/etc/orchestrator/config.yaml:ro\"\n",
        file.display()
    );
    std::fs::write(dir.join(OVERRIDE), text)?;
    Ok(())
}

fn owner<'a>(scene: &'a Scene) -> &'a Rpc {
    &scene.owner
}

fn other<'a>(scene: &'a Scene) -> &'a Rpc {
    &scene.other
}

fn nobody<'a>(scene: &'a Scene) -> &'a Rpc {
    &scene.nobody
}

fn public<'a>(scene: &'a Scene) -> &'a Rpc {
    &scene.public
}

type Who = for<'a, 'b> fn(&'a Scene<'b>) -> &'a Rpc;

fn sorted(json: &str) -> Result<String> {
    Ok(jq(&["-cS", "."], json)?.1)
}

fn no_store(headers: &str) -> bool {
    header(headers, "cache-control").contains("no-store")
}

impl Scene<'_> {
    fn expect(&mut self, name: &str, got: &str, want: &str) {
        self.sheet.expect(name, got, want);
    }

    /// Asks again, up to four times, what a limit of the public routes refused.
    fn patiently<T>(&self, ask: impl Fn() -> Result<T>, status: impl Fn(&T) -> &str) -> Result<T> {
        let mut answer = ask()?;
        for _ in 0..4 {
            if status(&answer) != "429" {
                break;
            }
            std::thread::sleep(self.second);
            answer = ask()?;
        }
        Ok(answer)
    }

    fn asked(&self, who: Who, procedure: &str, args: &[Arg]) -> Result<(Reply, String)> {
        self.patiently(
            || who(self).call_with_headers(procedure, args, false),
            |(reply, _)| &reply.status,
        )
    }

    /// A call that must answer `want`; what it answered, and its headers.
    fn call(
        &mut self,
        name: &str,
        who: Who,
        procedure: &str,
        args: &[Arg],
        want: &str,
    ) -> Result<(String, String)> {
        let (reply, headers) = self.asked(who, procedure, args)?;
        self.expect(name, &reply.status, want);
        Ok((reply.body, headers))
    }

    /// The same of a procedure of the thread, with `body` or none.
    fn on_thread(
        &mut self,
        name: &str,
        who: Who,
        procedure: &str,
        body: Option<&str>,
        want: &str,
    ) -> Result<String> {
        let thread = self.thread.clone();
        let mut args = vec![Arg::Text("threadId", &thread)];
        args.extend(body.map(|body| Arg::Json("body", body)));
        Ok(self.call(name, who, procedure, &args, want)?.0)
    }

    /// The same of the link, read by a signed-in person or by nobody.
    fn opens(&mut self, name: &str, who: Who, token: &str, want: &str) -> Result<(String, String)> {
        let procedure = if who(self).is_public() {
            "getPublicSharedThread"
        } else {
            "getSharedThread"
        };
        self.call(name, who, procedure, &[Arg::Text("token", token)], want)
    }

    /// A stream procedure called to its end: `200`, `refused` or the status, the frames and headers.
    fn stream(
        &mut self,
        name: &str,
        who: Who,
        procedure: &str,
        id: Arg,
        want: &str,
    ) -> Result<(String, String)> {
        let args = [id, Arg::Text("mode", "run")];
        let (reply, headers) = who(self).frames_with_headers(procedure, &args, Some(30))?;
        self.expect(name, &frames_code(&reply), want);
        Ok((reply.body, headers))
    }

    fn plain(&self, method: &str, path: &str, more: &[&str]) -> Result<Anonymous> {
        self.patiently(
            || anonymous(&self.base, method, path, more),
            |answer| &answer.status,
        )
    }

    /// What `program` makes of the owner's view of a thread.
    fn view_of(&self, thread: &str, program: &str) -> Result<String> {
        let reply = self
            .owner
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        jqr(program, &reply.body)
    }

    fn view(&self, program: &str) -> Result<String> {
        self.view_of(&self.thread, program)
    }

    /// How many events of a kind the export of a thread has.
    fn logged(&self, export: &str, kind: &str) -> Result<String> {
        show(
            export,
            &[Arg::Text("kind", kind)],
            "[.events[] | select(.kind == $kind)] | length",
        )
    }

    fn export(&self, thread: &str) -> Result<String> {
        self.owner.export_or(thread, r#"{"events":[]}"#)
    }

    /// Waits until the thread's last sequence number has not moved for four seconds: a title and a
    /// description may be on their way.
    fn settle(&self) -> Result<()> {
        let mut last = String::new();
        let mut same = 0;
        for _ in 0..60 {
            let now = self.view(".lastSeq // empty")?;
            if !now.is_empty() && now == last {
                same += 1;
            } else {
                same = 0;
                last = now;
            }
            if same >= 4 {
                break;
            }
            std::thread::sleep(self.second);
        }
        Ok(())
    }

    /// Whether the thread is done within `TIMEOUT`.
    fn ends_done(&self) -> Result<bool> {
        for look in 0..self.timeout * 2 {
            if look > 0 {
                std::thread::sleep(self.second / 2);
            }
            if state(&self.owner, &self.thread)? == "done" {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The orchestrator restarted on the stack's own file, or on the copy that says `public`, once it
    /// serves at that cap.
    fn set_cap(&mut self, cap: &str) -> Result<()> {
        let public = cap == "public";
        let marker = self.compose.dir.join(RESTART_NEEDED);
        if public {
            std::fs::write(&marker, "")?;
        }
        let up = self.compose.run(
            public,
            &[
                "up",
                "-d",
                "--no-build",
                "--no-deps",
                "--wait",
                "--wait-timeout",
                "180",
                "orchestrator",
            ],
        )?;
        if !up.status.success() {
            let said = [up.stdout, up.stderr].concat();
            let said = String::from_utf8_lossy(&said).into_owned();
            let last: Vec<&str> = said.lines().rev().take(5).collect();
            let last: Vec<&str> = last.into_iter().rev().collect();
            let what = format!(
                "the orchestrator could not be restarted at the cap {cap}: {}",
                last.join(" ")
            );
            return give_up(self.sheet, &what);
        }
        if !public {
            std::fs::remove_file(&marker)?;
        }
        for _ in 0..120 {
            let ready = anonymous(&self.base, "GET", "/readyz", &["--max-time", "10"])?;
            if ready.status == "200" && self.cap()? == cap {
                self.sheet.ok(&format!(
                    "the orchestrator serves again, at the cap {cap} (getMe says so)"
                ));
                return Ok(());
            }
            std::thread::sleep(self.second);
        }
        let what = format!("the orchestrator does not serve at the cap {cap} within 120 s");
        give_up(self.sheet, &what)
    }

    fn cap(&self) -> Result<String> {
        jqr(".sharing // empty", &self.owner.call("getMe", &[])?.body)
    }

    // --- what a reader may be given ------------------------------------------------------------

    /// The reader's view of the thread (the contract's SharedThread). A signed-in reader (`named`) is
    /// told the agent's display name; an anonymous one is given its id only (proposed 2026-10-14,
    /// awaiting the owner: ADR 0040, open question 84).
    fn check_view(&mut self, label: &str, view: &str, visibility: &str, named: bool) -> Result<()> {
        let (thread, agent) = (self.thread.clone(), self.agent.clone());
        self.expect(
            &format!("{label}: the view says what the link is served at"),
            &jqr(".visibility // empty", view)?,
            visibility,
        );
        self.expect(
            &format!("{label}: ... isOwner is false"),
            &jqr(".isOwner", view)?,
            "false",
        );
        self.expect(
            &format!("{label}: ... it names the thread"),
            &jqr(".id // empty", view)?,
            &thread,
        );
        self.expect(
            &format!("{label}: ... it names the agent by its id"),
            &jqr(".target.agentId // empty", view)?,
            &agent,
        );
        if named {
            let name = self.agent_name.clone();
            self.expect(
                &format!("{label}: ... it names the agent as the owner's agent list does (a signed-in reader has no list to look it up in)"),
                &jqr(".agentName // empty", view)?,
                &name,
            );
        } else {
            self.expect(
                &format!("{label}: ... it does not say the agent's name (an anonymous reader is given the id only, until the owner decides)"),
                &jqr("(.agentName != null)", view)?,
                "false",
            );
        }
        let more = if named { r#"["agentName"]"# } else { "[]" };
        let (read, extra) = super::scene::asked(
            view,
            &[Arg::Json("more", more)],
            r#"[to_entries[] | select(.value != null) | .key] - ["createdAt","description","id","isOwner","job","lastSeq","state","target","title","updatedAt","visibility"] - $more | join(" ")"#,
        )?;
        let extra = match (read, extra.as_str()) {
            (false, _) => "?",
            (true, "") => "none",
            (true, extra) => extra,
        };
        self.expect(
            &format!("{label}: ... only the keys of a reader (no owner, forkedFrom, tools, share, pinned, archived, nestedUnder)"),
            extra,
            "none",
        );
        self.sheet.check(
            !view.contains(&self.email),
            &format!("{label}: the owner's e-mail is nowhere in the view"),
            &format!("{label}: the owner's e-mail is in the view"),
        );
        Ok(())
    }

    /// The replay of a thread whose log ends in its share, which has no frame, ends with a cursor, the
    /// `lastSeq` of the reader's view: how a reader tells that its stream holds the whole log.
    fn check_head(&mut self, label: &str, frames: &str, view: &str) -> Result<()> {
        let last = jqr(
            r#".[-1] | select(type == "object") | "\(.kind) \(.seq)""#,
            frames,
        )?;
        let want = format!("cursor {}", jqr(".lastSeq", view)?);
        self.expect(
            &format!("{label}: ... the stream says where the log ends: its last item is a cursor, the view's lastSeq"),
            &last,
            &want,
        );
        Ok(())
    }

    /// The replay of the thread for one kind of reader.
    fn check_frames(&mut self, label: &str, body: &str, reader: Reader) -> Result<()> {
        let frames = events(body)?;
        let n = jqr("length", &frames)?;
        if n.parse::<u64>().unwrap_or(0) == 0 {
            self.sheet.bad(&format!(
                "{label}: the stream has no event ({})",
                head(body, 200)
            ));
            return Ok(());
        }
        self.sheet.ok(&format!(
            "{label}: the stream replays the thread ({n} events)"
        ));
        let said = jqr(
            r#"[.[] | select(.type == "TEXT_MESSAGE_CONTENT") | .delta] | join(" ")"#,
            &frames,
        )?;
        self.sheet.check(
            said.contains("football"),
            &format!("{label}: ... the person's question is in it"),
            &format!("{label}: ... the person's question is not in it"),
        );
        let actor = jqr(
            r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "user")] | first | .metadata["vymalo.actor"].name // empty"#,
            &frames,
        )?;
        let named = body.contains(&self.email);
        if reader == Reader::Owner {
            let email = self.email.clone();
            self.expect(
                &format!("{label}: ... the person's message is sent by them (their e-mail)"),
                &actor,
                &email,
            );
            self.sheet.check(
                named,
                &format!("{label}: ... the owner's e-mail is in their own stream (the control for the readers' streams)"),
                &format!("{label}: ... the owner's e-mail is not even in their own stream: the checks below would prove nothing"),
            );
        } else {
            self.expect(
                &format!("{label}: ... the person's message is sent by \"the owner\""),
                &actor,
                "the owner",
            );
            self.sheet.check(
                !named,
                &format!("{label}: ... the owner's e-mail is nowhere in the stream"),
                &format!("{label}: ... the owner's e-mail is in the stream"),
            );
        }
        let labelled = format!(
            r#"[{STEPS} | select(.kind == "tool" and .label == "Web search")] | length >= 1"#
        );
        self.sheet.check(
            holds(&frames, &[], &labelled)?,
            &format!("{label}: ... the step is there, with its label (Web search)"),
            &format!("{label}: ... no step labelled Web search"),
        );
        if reader == Reader::Public {
            let private =
                format!("[{STEPS} | (.input, .output, .detail) | select(. != null)] | length");
            self.expect(
                &format!("{label}: ... no step has an input, an output or a detail"),
                &jqr(&private, &frames)?,
                "0",
            );
            return Ok(());
        }
        let query = jqr(
            &format!("[{STEPS}.input.query // empty] | first // empty"),
            &frames,
        )?;
        self.sheet.check(
            query.contains("football"),
            &format!("{label}: ... the step has its input (the query: {query})"),
            &format!("{label}: ... the step has no input with the query (got '{query}')"),
        );
        let output = jqr(
            &format!("[{STEPS}.output.text // empty] | last // empty"),
            &frames,
        )?;
        self.sheet.check(
            output.contains("example.org/mock-search/"),
            &format!("{label}: ... and its output (the mock's links)"),
            &format!("{label}: ... the step has no output with the mock's links (got '{output}')"),
        );
        Ok(())
    }

    /// The headers of a stream that is open to read.
    fn check_stream_headers(&mut self, headers: &str) {
        let kind = header(headers, "content-type");
        self.sheet.check(
            kind.starts_with("application/json"),
            "... the frames of the stream, as one JSON array (it was an event stream)",
            &format!("... the content type is '{kind}', not JSON"),
        );
        self.sheet.check(
            no_store(headers),
            "... no-store",
            &format!(
                "... the stream is cacheable ('{}')",
                header(headers, "cache-control")
            ),
        );
    }

    /// What an anonymous request must NOT reach, with a link that exists. All of it is the edge's
    /// answer.
    fn edge_negatives(&mut self, label: &str, token: &str) -> Result<()> {
        let page = format!("/threads/{}", self.thread);
        let root = self.plain("GET", "/", &[])?;
        self.expect(
            &format!("{label}: GET / is sent to sign in"),
            &root.status,
            "302",
        );
        self.expect(
            &format!("{label}: ... to /oauth2/start, back to /"),
            header(&root.headers, "location"),
            "/oauth2/start?rd=/",
        );
        let sent = self.plain("GET", &page, &[])?;
        self.expect(
            &format!("{label}: GET /threads/<id> is sent to sign in"),
            &sent.status,
            "302",
        );
        self.expect(
            &format!("{label}: ... and back to it"),
            header(&sent.headers, "location"),
            &format!("/oauth2/start?rd={page}"),
        );
        let (thread, agent) = (self.thread.clone(), self.agent.clone());
        let id = Arg::Text("threadId", &thread);
        let link = Arg::Text("token", token);
        for (name, procedure, args) in [
            ("listThreads", "listThreads", vec![]),
            ("getThread", "getThread", vec![id]),
            ("getMe", "getMe", vec![]),
            ("connectThread", "connectThread", vec![id]),
            (
                &format!("runAgent {agent}"),
                "runAgent",
                vec![Arg::Text("agentId", &agent), Arg::Json("body", "{}")],
            ),
            (
                "the signed-in link, getSharedThread,",
                "getSharedThread",
                vec![link],
            ),
            (
                "the signed-in stream, connectSharedThread,",
                "connectSharedThread",
                vec![link],
            ),
        ] {
            let name = format!("{label}: {name} is 401");
            self.call(&name, nobody, procedure, &args, "401")?;
        }
        // The public procedures are all `POST /public/rpc/procedure.<name>`: what the edge must not let
        // through is a procedure of the signed-in schema asked at the public prefix, and a name that is
        // none: 401 at the edge or the 404 of a route that does not exist, never an answer.
        for procedure in ["listThreads", "getMe", "deleteThread", "noSuchProcedure"] {
            let status = self.asked(public, procedure, &[])?.0.status;
            let ok = if procedure == "noSuchProcedure" {
                "a public procedure that does not exist is not served".to_string()
            } else {
                format!("{procedure} asked at the public prefix is not served")
            };
            self.sheet.check(
                refused(&status),
                &format!("{label}: {ok}"),
                &format!(
                    "{label}: {procedure} asked at /public/rpc is answered {status}, want a refusal"
                ),
            );
        }
        // The matcher of the edge ignores case, merges `//`, decodes `%2F` and resolves `..`, and sends
        // the request as it came, so a near miss reaches a router that matches exactly.
        for near in [
            "/public/rpc/procedure.getPublicSharedThread/../../../rpc/procedure.listThreads",
            "/public/rpc/procedure.getPublicSharedThread/%2e%2e/%2e%2e/%2e%2e/rpc/procedure.listThreads",
            "/PUBLIC/RPC/procedure.getPublicSharedThread",
            "//public/rpc/procedure.listThreads",
            "/public//rpc/procedure.listThreads",
        ] {
            let json = "content-type: application/json";
            let status = self
                .plain("POST", near, &["--path-as-is", "-H", json, "-d", "{}"])?
                .status;
            self.sheet.check(
                refused(&status),
                &format!("{label}: {near} is not served ({status})"),
                &format!("{label}: {near} answered {status}, want 401 or 404"),
            );
        }
        Ok(())
    }

    // --- the scenario --------------------------------------------------------------------------

    fn a_thread_to_share(&mut self) -> Result<()> {
        self.sheet
            .say("== a thread with a tool step, as the owner has it");
        let question = "Who won the football world cup in 2014?";
        let (code, _) = run_message(
            &self.owner,
            &self.agent,
            &self.thread,
            question,
            "{}",
            self.timeout,
        )?;
        self.expect("the run is accepted", &code, "200");
        if !self.ends_done()? {
            let what = format!(
                "the thread did not end done (it is '{}')",
                state(&self.owner, &self.thread)?
            );
            return give_up(self.sheet, &what);
        }
        self.sheet.ok("the thread ends done");
        // From here the thread has a link to take down.
        std::fs::write(self.compose.dir.join(THREAD), &self.thread)?;
        self.settle()?;
        let agent = self.agent.clone();
        self.agent_name = show(
            &self.owner.call("listAgents", &[])?.body,
            &[Arg::Text("id", &agent)],
            "[.[] | select(.id == $id) | .name] | first // empty",
        )?;
        self.sheet.check(
            !self.agent_name.is_empty(),
            &format!(
                "the owner's agent list names {agent}: '{}' (the control for the readers' view)",
                self.agent_name
            ),
            &format!("listAgents does not list {agent}"),
        );
        let email = self.email.clone();
        self.expect(
            "the owner's view of it names the owner (the control: a reader must not)",
            &self.view(".owner")?,
            &email,
        );
        self.is_private("it is private: no share in the owner's view")?;
        let thread = self.thread.clone();
        let id = Arg::Text("threadId", &thread);
        let name = "the owner's own stream of it is 200";
        let (frames, _) = self.stream(name, owner, "connectThread", id, "200")?;
        self.check_frames("the owner", &frames, Reader::Owner)
    }

    fn is_private(&mut self, name: &str) -> Result<()> {
        let shared = self.view(SHARED)?;
        self.expect(name, &shared, "false");
        Ok(())
    }

    /// The first link.
    fn the_owner_shares(&mut self) -> Result<String> {
        self.sheet.say("== at the cap internal: the owner shares, another signed-in user reads, and cannot write");
        let cap = self.cap()?;
        self.expect(
            "the stack's cap is internal for the owner (getMe)",
            &cap,
            "internal",
        );
        let share = self.on_thread(
            "sharing as internal is 200",
            owner,
            "shareThread",
            Some(INTERNAL),
            "200",
        )?;
        self.expect(
            "... it says internal and internal",
            &jqr(r#"[.visibility, .effective] | join(" ")"#, &share)?,
            "internal internal",
        );
        let token = jqr(TOKEN, &share)?;
        self.expect(
            "... the link is /s/<token>, a token of 43 characters (32 bytes)",
            &token.chars().count().to_string(),
            "43",
        );
        let url = jqr(".url // empty", &share)?;
        self.sheet.check(
            url.ends_with(&format!("/s/{token}")),
            "... the link ends with the token",
            &format!("... the link is not <origin>/s/<token>: {url}"),
        );
        let view = self
            .owner
            .call("getThread", &[Arg::Text("threadId", &self.thread)])?;
        self.expect(
            "... the owner's thread says it is shared, with the link",
            &show(
                &view.body,
                &[Arg::Text("t", &format!("/s/{token}"))],
                r#"[.share.visibility, .share.effective, (.share.url | endswith($t))] | join(" ")"#,
            )?,
            "internal internal true",
        );
        let export = self.export(&self.thread)?;
        self.expect(
            "the log has the share, as one thread_shared event",
            &self.logged(&export, "thread_shared")?,
            "1",
        );
        // An empty token is in every text: it is no token, and the check fails.
        self.sheet.check(
            !export.contains(&token),
            "the export holds no token (the log has the digest of the nonce, never the link)",
            "the export holds the token: the log must never hold a capability",
        );

        let (view, headers) =
            self.opens("another user opens the link: 200", other, &token, "200")?;
        self.expect(
            "... no-store",
            header(&headers, "cache-control"),
            "private, no-store",
        );
        self.expect(
            "... noindex",
            header(&headers, "x-robots-tag"),
            "noindex, nofollow",
        );
        self.check_view("the second user's view", &view, "internal", true)?;
        let (own, _) = self.opens("the owner opens their own link: 200", owner, &token, "200")?;
        self.expect(
            "... as the owner (isOwner)",
            &jqr(".isOwner", &own)?,
            "true",
        );
        let link = Arg::Text("token", &token);
        let name = "the second user's stream of the link is 200";
        let (frames, headers) = self.stream(name, other, "connectSharedThread", link, "200")?;
        self.check_stream_headers(&headers);
        let label = "the second user's stream";
        self.check_frames(label, &frames, Reader::Internal)?;
        self.check_head(label, &frames, &view)?;
        Ok(token)
    }

    /// The body is that of every other 404.
    fn same_404(&mut self, name: &str, body: &str) -> Result<()> {
        let want = self.not_found.clone();
        self.expect(name, &sorted(body)?, &want);
        Ok(())
    }

    fn the_one_404(&mut self, token: &str) -> Result<()> {
        self.sheet.say(
            "== at the cap internal: nobody is anonymous, and the public routes answer the one 404",
        );
        self.opens(
            "an anonymous GET of the signed-in link is 401, at the edge",
            nobody,
            token,
            "401",
        )?;
        let (body, headers) = self.opens("an anonymous GET of the public link of an internal thread is 404 (it reaches the orchestrator)", public, token, "404")?;
        self.not_found = sorted(&body)?;
        let kind = header(&headers, "content-type");
        self.expect(
            "... application/json, no-store",
            &format!(
                "{}|{}",
                kind.split(';').next().unwrap_or_default(),
                u8::from(no_store(&headers))
            ),
            "application/json|1",
        );
        let (body, _) = self.opens("a guess is a 404 too", public, GUESS, "404")?;
        self.same_404("... with the same body (one 404 for every cause)", &body)?;
        let forged = self
            .public
            .sending(NO_TOKEN)
            .also("X-Auth-Request-Email: admin@example.com");
        let link = Arg::Text("token", GUESS);
        let status = forged.status("getPublicSharedThread", &[link])?;
        self.expect("a guess with a bearer that is no token and an identity header is the same 404 (the edge asks nobody on the public routes)", &status, "404");
        self.stream(
            "the public stream of an internal thread is refused",
            public,
            "connectPublicSharedThread",
            Arg::Text("token", token),
            "refused",
        )?;
        let (body, _) = self.opens(
            "the signed-in link of a guess is 404 for a signed-in user",
            other,
            GUESS,
            "404",
        )?;
        self.same_404("... with the same body", &body)?;
        let refusal = self.on_thread(
            "the owner shares as public: 409 over the cap",
            owner,
            "shareThread",
            Some(PUBLIC),
            "409",
        )?;
        self.expect("... over_cap", &error_code(&refusal)?, "over_cap");
        let visibility = self.view(".share.visibility")?;
        self.expect(
            "... and the thread is still internal",
            &visibility,
            "internal",
        );
        Ok(())
    }

    fn nothing_else_at_the_edge(&mut self, token: &str) -> Result<()> {
        self.sheet
            .say("== at the cap internal: the edge lets nothing else through");
        self.edge_negatives("anonymous, internal link", token)?;
        let page = format!("/s/{token}");
        for (path, shown) in [
            (page.as_str(), "/s/<token>"),
            ("/favicon.ico", "/favicon.ico"),
            ("/icon.svg", "/icon.svg"),
            ("/apple-icon.png", "/apple-icon.png"),
            ("/manifest.webmanifest", "/manifest.webmanifest"),
            ("/brand/none.svg", "/brand/none.svg"),
            (
                "/_next/static/share-e2e-none.js",
                "/_next/static/share-e2e-none.js",
            ),
        ] {
            let status = self.plain("GET", path, &[])?.status;
            self.sheet.check(
                ["200", "404"].contains(&status.as_str()),
                &format!("anonymous GET {shown} reaches the web with no sign-in ({status}, not the edge's redirect)"),
                &format!("anonymous GET {shown} is {status}, want the web's own answer (200 or 404)"),
            );
        }
        let page = self.page(
            "the page of the link is served with no sign-in (200)",
            token,
        )?;
        let kind = header(&page.headers, "content-type");
        self.sheet.check(
            kind.starts_with("text/html"),
            "... as HTML",
            &format!("... the content type is '{kind}'"),
        );
        self.expect(
            "... and keeps the link out of other sites' referrers (Referrer-Policy)",
            header(&page.headers, "referrer-policy"),
            "same-origin",
        );
        Ok(())
    }

    fn page(&mut self, name: &str, token: &str) -> Result<Anonymous> {
        let page = self.plain("GET", &format!("/s/{token}"), &[])?;
        self.expect(name, &page.status, "200");
        Ok(page)
    }

    fn no_write(&mut self, token: &str) -> Result<()> {
        self.sheet.say(
            "== at the cap internal: any write by the second user is refused, and changes nothing",
        );
        let as_it_is = |scene: &Self| -> Result<String> {
            sorted(&scene.view("{state, title, lastSeq, share}")?)
        };
        let before = as_it_is(self)?;
        for (name, procedure, body) in [
            ("share as public: 404", "shareThread", Some(PUBLIC)),
            ("share as internal: 404", "shareThread", Some(INTERNAL)),
            ("a new link: 404", "rotateThreadShare", None),
            ("take the link down: 404", "unshareThread", None),
            (
                "rename it: 404",
                "patchThread",
                Some(r#"{"title":"taken over"}"#),
            ),
            ("cancel it: 404", "cancelThread", None),
            ("fork it: 404", "forkThread", Some(r#"{"after":1}"#)),
            ("delete it: 404", "deleteThread", None),
        ] {
            self.on_thread(name, other, procedure, body, "404")?;
        }
        let (code, _) = run_message(
            &self.other,
            &self.agent,
            &self.thread,
            "hello from the reader",
            "{}",
            self.timeout,
        )?;
        self.expect("send it a message over AG-UI: refused", &code, "refused");
        self.on_thread("read it by its id: 404", other, "getThread", None, "404")?;
        let (code, _) = self.other.export_coded(&self.thread)?;
        self.expect("export it: 404", &code, "404");
        let thread = self.thread.clone();
        let id = Arg::Text("threadId", &thread);
        let name = "stream it by its id: refused";
        self.stream(name, other, "connectThread", id, "refused")?;
        let listed = self.listed(other, &thread, "")?;
        self.expect("it is not in their list", &listed, "0");
        let after = as_it_is(self)?;
        self.expect(
            "the thread is as it was (state, title, last event, share)",
            &after,
            &before,
        );
        self.opens("and the link still opens for them", other, token, "200")?;
        Ok(())
    }

    /// How many threads of the person's list have this id, and `more`.
    fn listed(&self, who: Who, thread: &str, more: &str) -> Result<String> {
        let list = who(self).call("listThreads", &[Arg::Json("limit", "100")])?;
        show(
            &list.body,
            &[Arg::Text("id", thread)],
            &format!("[.[] | select(.id == $id{more})] | length"),
        )
    }

    /// The link that replaces the first one.
    fn a_new_link(&mut self, old: &str) -> Result<String> {
        self.sheet.say("== a new link kills the old one");
        let share = self.on_thread(
            "POST /share/rotate is 200",
            owner,
            "rotateThreadShare",
            None,
            "200",
        )?;
        let new = jqr(TOKEN, &share)?;
        self.sheet.check(
            !new.is_empty() && new != old,
            "... the link is another one",
            &format!("... the link did not change ({new})"),
        );
        self.opens(
            "the old link is a 404 for the second user",
            other,
            old,
            "404",
        )?;
        self.opens("the new link opens for them", other, &new, "200")?;
        let visibility = self.view(".share.visibility")?;
        self.expect("the thread is still internal", &visibility, "internal");
        Ok(new)
    }

    /// Takes the link down under a stream that is open on it. Every stream ends by itself after the
    /// deployment's lifetime (60 s, ADR 0082), so it is said to be open at the revoke: what is proved
    /// is that the revocation ended it.
    fn revoked_under(&mut self, what: &str, who: Who, token: &str) -> Result<()> {
        let procedure = if who(self).is_public() {
            "connectPublicSharedThread"
        } else {
            "connectSharedThread"
        };
        let args = [Arg::Text("token", token)];
        let mut open = who(self).start_frames(procedure, &args, self.timeout)?;
        // An RPC stream is answered as one array when it has ended, so that it delivers cannot be seen
        // here: this gives the call a moment to be opened.
        std::thread::sleep(self.second * 3);
        let running = open.running()?;
        self.sheet.check(
            running,
            &format!("{what} is still open when the link is taken down"),
            &format!("{what} had already ended before the link was taken down"),
        );
        self.unshare("unshareThread is 200 (204 on the route)")?;
        match self.ended(open)? {
            None => self
                .sheet
                .bad(&format!("{what} did not end within 60 s of the revocation")),
            Some(status) => self.sheet.check(
                status != "000",
                &format!("{what} ENDED by itself (status {status})"),
                &format!("{what} was still open when the call gave up (status 000)"),
            ),
        }
        Ok(())
    }

    /// The status of the call once it has ended; none when it has not within 60 s.
    fn ended(&self, mut open: Pending) -> Result<Option<String>> {
        for _ in 0..120 {
            if !open.running()? {
                return Ok(Some(open.wait()?.0));
            }
            std::thread::sleep(self.second / 2);
        }
        Ok(None)
    }

    fn unshare(&mut self, name: &str) -> Result<()> {
        self.on_thread(name, owner, "unshareThread", None, "200")?;
        Ok(())
    }

    /// The link made after the revocation of the second.
    fn a_revocation(&mut self, first: &str, second: &str) -> Result<String> {
        self.sheet
            .say("== at the cap internal: revoking ends the stream open on the link");
        self.revoked_under("the open stream", other, second)?;
        self.opens(
            "the link is a 404 for the second user",
            other,
            second,
            "404",
        )?;
        self.stream(
            "its stream is refused",
            other,
            "connectSharedThread",
            Arg::Text("token", second),
            "refused",
        )?;
        self.opens(
            "... and for the owner reading their own link",
            owner,
            second,
            "404",
        )?;
        self.opens("the public route is a 404 too", public, second, "404")?;
        self.is_private("the thread is private again: no share in the owner's view")?;
        let export = self.export(&self.thread)?;
        self.expect(
            "the log has the revocation: a thread_unshared event",
            &self.logged(&export, "thread_unshared")?,
            "1",
        );
        self.unshare("a second unshareThread is 200 (nothing to take down; 204 on the route)")?;
        let share = self.on_thread(
            "sharing it again is 200",
            owner,
            "shareThread",
            Some(INTERNAL),
            "200",
        )?;
        let third = jqr(TOKEN, &share)?;
        self.sheet.check(
            !third.is_empty() && third != first && third != second,
            "... with a new link: a revoked one never comes back",
            "... the link is one of the earlier ones",
        );
        self.opens("the revoked link is still a 404", other, second, "404")?;
        self.opens("and the new one opens", other, &third, "200")?;
        Ok(third)
    }

    fn the_cap_public(&mut self, token: &str) -> Result<()> {
        self.sheet.say("== the cap public: the orchestrator is restarted on a copy of its own file with sharing.mode public");
        self.set_cap("public")?;
        let cap = self.cap()?;
        self.expect("getMe says public", &cap, "public");
        self.opens("the link made at the cap internal is the same link (the nonce is in the row, the secret is the stack's)", other, token, "200")?;
        let share = self.on_thread(
            "widening it to public is 200",
            owner,
            "shareThread",
            Some(PUBLIC),
            "200",
        )?;
        self.expect(
            "... public and public",
            &jqr(r#"[.visibility, .effective] | join(" ")"#, &share)?,
            "public public",
        );
        self.expect(
            "... and it is THE SAME LINK (a widening keeps the nonce)",
            &jqr(TOKEN, &share)?,
            token,
        );
        Ok(())
    }

    fn an_anonymous_reader(&mut self, token: &str) -> Result<()> {
        self.sheet
            .say("== the cap public: an anonymous curl reads the thread");
        let (view, headers) = self.opens(
            "getPublicSharedThread with no credential is 200",
            public,
            token,
            "200",
        )?;
        let kind = header(&headers, "content-type");
        self.expect(
            "... json",
            kind.split(';').next().unwrap_or_default(),
            "application/json",
        );
        self.sheet.check(
            no_store(&headers),
            "... no-store",
            &format!("... cacheable ('{}')", header(&headers, "cache-control")),
        );
        self.expect(
            "... noindex",
            header(&headers, "x-robots-tag"),
            "noindex, nofollow",
        );
        self.check_view("the anonymous view", &view, "public", false)?;
        // The identity is ignored: the owner's bearer, and one that oauth2-proxy would refuse.
        let link = [Arg::Text("token", token)];
        let named = self
            .public
            .sending(self.owner.auth())
            .also(&format!("X-Auth-Request-Email: {}", self.email));
        let same = named.call("getPublicSharedThread", &link)?.body;
        self.expect(
            "the same request with the owner's bearer token changes nothing: isOwner false",
            &jqr(".isOwner", &same)?,
            "false",
        );
        let keys = r#"keys | join(",")"#;
        self.expect(
            "... and the answer is as anybody's, down to the keys",
            &jqr(keys, &same)?,
            &jqr(keys, &view)?,
        );
        let status = self
            .public
            .sending(NO_TOKEN)
            .status("getPublicSharedThread", &link)?;
        self.expect(
            "a bearer that is no token is ignored: 200, not the 401 oauth2-proxy would give",
            &status,
            "200",
        );
        let (frames, headers) = self.stream(
            "the public replay, connectPublicSharedThread with no credential, is 200",
            public,
            "connectPublicSharedThread",
            link[0],
            "200",
        )?;
        self.check_stream_headers(&headers);
        self.expect(
            "... noindex",
            header(&headers, "x-robots-tag"),
            "noindex, nofollow",
        );
        self.check_frames("the anonymous stream", &frames, Reader::Public)?;
        self.check_head("the anonymous stream", &frames, &view)?;
        let label = "the signed-in reader of the public link";
        let name = "a signed-in user's stream of the same public link is 200";
        let (frames, _) = self.stream(name, other, "connectSharedThread", link[0], "200")?;
        self.check_frames(label, &frames, Reader::Internal)?;
        self.check_head(label, &frames, &view)?;
        let nothing = "0".repeat(64);
        let file = self.public.file(
            "readPublicSharedArtifact",
            &[link[0], Arg::Text("sha256", &nothing)],
        )?;
        self.expect(
            "files are off for a public reader (sharing.public.files): the route is the one 404",
            &file.code,
            "404",
        );
        self.page("the page of the link is served with no sign-in", token)?;
        self.edge_negatives("anonymous, public link", token)
    }

    /// The fork's id.
    fn a_fork_is_private(&mut self, token: &str) -> Result<String> {
        self.sheet
            .say("== the cap public: a fork of the shared thread is private");
        self.settle()?;
        let last = jqr("[.events[].seq] | max // 0", &self.export(&self.thread)?)?;
        let fork = uuid()?;
        let body = made(
            &[Arg::Text("id", &fork), Arg::Json("after", &last)],
            "{after: $after, id: $id}",
        )?;
        self.on_thread(
            "forking the shared thread is 200 (201 on the route)",
            owner,
            "forkThread",
            Some(&body),
            "200",
        )?;
        let thread = self.thread.clone();
        let parent = self.view_of(&fork, ".forkedFrom.threadId")?;
        self.expect("the fork says where it came from", &parent, &thread);
        let copied = self.logged(&self.export(&fork)?, "thread_shared")?;
        self.expect(
            "the fork's log carries the copy of the share event, as history (the control)",
            &(copied.parse::<u64>().unwrap_or(0) >= 1).to_string(),
            "true",
        );
        let shared = self.view_of(&fork, SHARED)?;
        self.expect(
            "the fork is PRIVATE: no share in its owner's view",
            &shared,
            "false",
        );
        let listed = self.listed(owner, &fork, " and .share != null")?;
        self.expect("... nor in the owner's list", &listed, "0");
        let id = [Arg::Text("threadId", &fork)];
        let name = "the second user cannot read it (404)";
        self.call(name, other, "getThread", &id, "404")?;
        let name = "an anonymous request cannot (401)";
        self.call(name, nobody, "getThread", &id, "401")?;
        let (view, _) = self.opens(
            "the parent's public link still shows the parent, not the fork",
            public,
            token,
            "200",
        )?;
        self.expect("... the parent's id", &jqr(".id", &view)?, &thread);
        Ok(fork)
    }

    fn a_public_revocation(&mut self, token: &str, fork: &str) -> Result<()> {
        self.sheet
            .say("== the cap public: revoking ends the stream an anonymous reader has open");
        self.revoked_under("the open public stream", public, token)?;
        let (body, _) = self.opens("the public link is a 404 for anybody", public, token, "404")?;
        self.stream(
            "... the public stream too",
            public,
            "connectPublicSharedThread",
            Arg::Text("token", token),
            "refused",
        )?;
        self.same_404("... with the body of every other 404", &body)?;
        self.opens(
            "the signed-in link is a 404 for the second user",
            other,
            token,
            "404",
        )?;
        self.is_private("the thread is private again")?;
        let shared = self.view_of(fork, SHARED)?;
        self.expect(
            "the fork never had a link, and the parent's revocation did not give it one",
            &shared,
            "false",
        );
        Ok(())
    }

    fn the_cap_back(&mut self) -> Result<()> {
        self.sheet.say("== the cap back at internal: a link that was made public is a 404 on the public routes");
        let share = self.on_thread(
            "sharing the thread as public again is 200 (the cap is still public)",
            owner,
            "shareThread",
            Some(PUBLIC),
            "200",
        )?;
        let token = jqr(TOKEN, &share)?;
        self.opens("... and an anonymous curl reads it", public, &token, "200")?;
        self.set_cap("internal")?;
        let cap = self.cap()?;
        self.expect("getMe says internal again", &cap, "internal");
        let (body, _) = self.opens("the public link is a 404 for an anonymous curl, at the orchestrator (the cap narrowed it)", public, &token, "404")?;
        self.same_404("... with the one 404 body", &body)?;
        self.stream(
            "... the public stream too",
            public,
            "connectPublicSharedThread",
            Arg::Text("token", &token),
            "refused",
        )?;
        let (view, _) = self.opens(
            "a signed-in user still reads it, served as internal",
            other,
            &token,
            "200",
        )?;
        self.expect(
            "... visibility internal",
            &jqr(".visibility", &view)?,
            "internal",
        );
        let both = self.view(r#"[.share.visibility, .share.effective] | join(" ")"#)?;
        self.expect(
            "the owner's view says public stored and internal served: nothing was rewritten",
            &both,
            "public internal",
        );
        self.page(
            "the page is still served with no sign-in (the edge does not know the cap)",
            &token,
        )?;
        self.edge_negatives("anonymous, public link under the cap internal", &token)?;
        self.unshare("taking the link down is 200 (204 on the route)")?;
        self.is_private("the thread is private")
    }
}

/// The identity layer's answer, or that of a route that is none.
fn refused(status: &str) -> bool {
    ["401", "404"].contains(&status)
}

#[cfg(test)]
mod tests {
    use super::super::testing::answering;
    use super::*;

    /// A stack at the cap `internal` that says yes to all.
    fn stack() -> Result<String> {
        answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"researcher","name":"Researcher"}]"#
            } else if path.ends_with("runAgent") {
                "[]"
            } else {
                r#"{"sharing":"internal","state":"done","lastSeq":3,"url":"http://x/s/abc"}"#
            };
            (200, body.into())
        })
    }

    fn scenario(base: &str, docker: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "2"),
        ]);
        let docker = ["sh", "-c", docker, "docker"].map(String::from).to_vec();
        let quick = Duration::from_millis(1);
        run_with(&env, sheet, docker, |_| Ok(Box::new(())), quick)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&stack()?, "echo id", &mut sheet)?, 1);
        let said = |line: &str| sheet.lines.iter().any(|l| l.contains(line));
        assert!(said("FAIL ... the link is /s/<token>"), "{:?}", sheet.lines);
        assert!(said("FAIL delete it: 404: expected '404', got '200'"));
        assert!(said("listThreads is 401: expected '401', got '200'"));
        assert!(said(
            "FAIL the orchestrator does not serve at the cap public"
        ));
        assert!(said("share e2e FAILED"));
        Ok(())
    }

    #[test]
    fn a_stack_without_docker_is_skipped() -> Result<()> {
        let base = stack()?;
        for docker in ["exit 1", "true"] {
            assert_eq!(scenario(&base, docker, &mut Sheet::new())?, 77);
        }
        Ok(())
    }

    #[test]
    fn a_stack_that_does_not_answer_is_not_the_one() -> Result<()> {
        let mut sheet = Sheet::new();
        assert_eq!(scenario("http://127.0.0.1:1", "echo id", &mut sheet)?, 2);
        Ok(())
    }

    #[test]
    fn the_copy_differs_in_one_line() {
        let config = "a:\n  mode: internal\nsharing:\n  x: 1\n  mode: internal\n";
        let copy = "a:\n  mode: internal\nsharing:\n  x: 1\n  mode: public\n";
        assert_eq!(at_public(config).as_deref(), Some(copy));
        assert_eq!(at_public("sharing:\n  mode: disabled\n"), None);
    }

    #[test]
    fn the_stacks_own_file_can_be_copied() -> Result<()> {
        let config = std::fs::read_to_string(root().join("dev/orchestrator.yaml"))?;
        assert!(at_public(&config).is_some());
        Ok(())
    }
}
