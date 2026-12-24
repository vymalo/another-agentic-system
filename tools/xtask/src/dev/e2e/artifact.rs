//! A file handed from an agent to a person (ADR 0032): the coder makes three files in a scratch
//! project, shares each with `share_file` (an A2A artifact with a `raw` part), the orchestrator keeps
//! them in its artifact store and the thread's log holds only references, the coder then places two
//! of them in a surface with the catalog's `Image`, and the API serves the bytes to the thread's
//! owner and to nobody else.
//!
//! `share_file` is a tool of adam-coder (adam-rs ADR 0012): the agents that are only a folder have no
//! workspace. The task pushes nothing, so it runs as `coder-share`: the same coder, no gate. Its
//! model is `mock-coder` and the keyword `[mock:share]` selects the script (dev/wiremock/coder-share,
//! ours, not vendored; `cargo xtask check agent-mocks` plays it), one model call each:
//! `start_scratch`; `write_file` chart.svg (an SVG with a script and two event handlers in it, on
//! purpose); `write_file` report.json; `run` (makes square.png); `share_file` for each of the three;
//! `ui_catalog`; `show` (a Text and two `Image`s, by the sha256 of the files); then the answer. The
//! three files are dev/wiremock/coder-share/files/, the one source of the bytes.
//!
//! The checks:
//! * the shipped catalog is a `ui-catalog/v2` document and has an `Image`, and the agents are listed;
//! * the run ends RUN_FINISHED (success) and the thread `done`, with no `error` in its log;
//! * KEPT: exactly three file artifacts, in the order they were shared, in the AG-UI frames
//!   (`vymalo.artifact`: the href, the hash of the fixture file, its size, name, sniffed media type
//!   and preview) and in the log, whose entries hold the reference and no bytes;
//! * ORDER: every file the surface places is in the thread before the surface is; the surface holds a
//!   Text and two `Image`s with an alt each, and none of the JSON; the model's calls were answered as
//!   adam answers them (adam-rs ADR 0033);
//! * SERVED: `readArtifact` (through the edge; the href is a name, ADR 0133) answers a head with the
//!   type and the size, an inline disposition, an immutable private cacheControl and an etag of the
//!   hash; the PNG's and the JSON's bytes hash to `sha256`; the SVG inline is SANITIZED and with
//!   `download: true` the ORIGINAL bytes;
//! * NOT SERVED: another user, another thread of the same person, a thread that does not exist, a
//!   hash the thread holds no file for and one that is no hash are each a 404; a bad `download` value
//!   is refused by the schema;
//! * the coder's model mock answered every request.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `OTHER_EMAIL` (someone-else@example.com), `MOCK_OPENAI_URL`
//! (http://127.0.0.1:${MOCK_OPENAI_PORT:-8091}, the coder's model), `CATALOG_FILE` and `CATALOG_LOCK`
//! (the web's catalog.json and catalog.lock.json), `FILES_DIR` (dev/wiremock/coder-share/files),
//! `TIMEOUT` (120, the seconds to wait for a run to end), `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-openai` first. It runs against the `split` profile too (a
//! worker keeps the file, the control plane serves it: the two must see the same directory).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use super::cards::{Catalog, Surface};
use super::delete::sha256;
use super::rail::invalid;
use super::rpc::{Arg, File, Rpc, auth_header, events_of, frames_code};
use super::talk::{all_matched, answered, holds, or_none, outcome, said_live, why, with};
use super::{
    Env, Sheet, empty_journal, finished, head, jq, jqr, message_input, of, taken, uuid,
    wait_stopped,
};

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    let body = body(env, root, sheet);
    finished(sheet, body, "artifact e2e")
}

/// One of the files the coder makes, and what the thread must say about it.
struct Made {
    /// The name of its artifact.
    title: &'static str,
    file: &'static str,
    media: &'static str,
    preview: &'static str,
    sha: String,
    size: usize,
}

impl Made {
    fn of(
        dir: &Path,
        title: &'static str,
        file: &'static str,
        media: &'static str,
        preview: &'static str,
    ) -> Result<Self> {
        let path = dir.join(file);
        let bytes = std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
        Ok(Self {
            title,
            file,
            media,
            preview,
            sha: sha256(&bytes)?,
            size: bytes.len(),
        })
    }
}

struct Files {
    svg: Made,
    png: Made,
    json: Made,
}

impl Files {
    /// In the order the coder shares them.
    fn all(&self) -> [&Made; 3] {
        [&self.svg, &self.png, &self.json]
    }

    fn joined(&self, each: impl Fn(&Made) -> String) -> String {
        self.all().map(each).join(",")
    }
}

struct Stack {
    rpc: Rpc,
    /// Another user, through the edge like the owner.
    other: Rpc,
    other_email: String,
    openai: String,
    timeout: u64,
}

/// One run, read to its end.
struct Run {
    outcome: String,
    /// The state the thread ended in; empty when it was never read.
    state: String,
    /// The words the agent spoke in this run.
    said: String,
    /// Every event of the thread so far, a JSON array.
    events: String,
}

impl Stack {
    /// Runs one message and waits for the run to end; `None` when it was not accepted (said).
    fn stream(
        &self,
        sheet: &mut Sheet,
        label: &str,
        agent: &str,
        thread: &str,
        input: &str,
    ) -> Result<Option<Run>> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let reply = self.rpc.frames(
            "runAgent",
            &[Arg::Text("agentId", agent), Arg::Json("body", input)],
            Some(self.timeout),
        )?;
        let code = frames_code(&reply);
        if code != "200" {
            sheet.bad(&format!(
                "{label}: runAgent {agent} answered HTTP {code}: {} {}",
                head(&reply.error, 300),
                head(&reply.body, 400)
            ));
            return Ok(None);
        }
        // A stream that ends is not a run that ended (ADR 0082), and this one takes minutes.
        let frames = self.rpc.run_to_end(thread, &reply.body, self.timeout)?;
        let events = events_of(&frames)?;
        let (outcome, said) = (outcome(&events)?, said_live(&events)?);
        let state = wait_stopped(&self.rpc, thread, Duration::from_secs(2), deadline)?;
        let events = self.rpc.log_of(thread)?;
        sheet.say(format!(
            "{label}: the agent said: {}",
            or_none(&said, "<nothing>")
        ));
        Ok(Some(Run {
            outcome,
            state,
            said,
            events,
        }))
    }

    /// `readArtifact` as the owner; `download` is the JSON of that member.
    fn get(&self, thread: &str, sha: &str, download: Option<&str>) -> Result<File> {
        read(&self.rpc, thread, sha, download)
    }

    fn requests(&self) -> Result<String> {
        answered(&self.openai, "mock-coder")
    }

    /// The same person, other arguments: each is the same not_found.
    fn not_found(&self, sheet: &mut Sheet, what: &str, thread: &str, sha: &str) -> Result<()> {
        let file = self.get(thread, sha, None)?;
        refused(sheet, what, &file, &file.code, "404");
        Ok(())
    }
}

fn read(person: &Rpc, thread: &str, sha: &str, download: Option<&str>) -> Result<File> {
    let mut args = vec![Arg::Text("threadId", thread), Arg::Text("sha256", sha)];
    args.extend(download.map(|value| Arg::Json("download", value)));
    person.file("readArtifact", &args)
}

fn refused(sheet: &mut Sheet, what: &str, file: &File, got: &str, want: &str) {
    sheet.check(
        got == want,
        &format!("{what}: {want}"),
        &format!(
            "{what}: status {}, want {want} ({})",
            file.code,
            head(&file.head, 200)
        ),
    );
}

/// One member of a file's head, as the header of the old route said it; empty when it has none.
fn field(file: &File, name: &str) -> Result<String> {
    with(&file.head, &[("n", name)], ".[$n] // empty")
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<()> {
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let other_email = env.or("OTHER_EMAIL", "someone-else@example.com");
    let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let other = auth_header(env, &other_email)?;
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        other: Rpc::new(env, &base, other)?,
        other_email,
        openai: env.url("MOCK_OPENAI_URL", &port("MOCK_OPENAI_PORT", "8091")),
        timeout: env.seconds("TIMEOUT", 120)?,
    };
    let dir = env.get("FILES_DIR").map_or_else(
        || root.join("dev/wiremock/coder-share/files"),
        PathBuf::from,
    );
    let catalog = Catalog::of(
        env,
        root,
        sheet,
        &["chart.svg", "square.png", "report.json"].map(|name| dir.join(name)),
        "CATALOG_FILE and CATALOG_LOCK name the screen's catalog and its lock, FILES_DIR the files the script makes",
    )?;
    let files = Files {
        svg: Made::of(&dir, "Chart", "chart.svg", "image/svg+xml", "image")?,
        png: Made::of(&dir, "Square", "square.png", "image/png", "image")?,
        json: Made::of(&dir, "Report", "report.json", "application/json", "text")?,
    };
    let line = files
        .all()
        .map(|made| format!("{} {} ({} bytes)", made.file, made.sha, made.size));
    sheet.say(line.join(", "));

    if !catalog.is_v2(sheet)? {
        return Ok(());
    }
    if !holds(&catalog.document, &[], r#".components | has("Image")"#)? {
        sheet.bad(
            "the shipped catalog has no Image: this scenario needs catalog version 4 or later",
        );
        return Ok(());
    }
    sheet.ok(&format!(
        "the screen's catalog ({}, version {}) has an Image",
        catalog.id, catalog.version
    ));
    if !the_agents(&stack, sheet)? {
        return Ok(());
    }
    empty_journal(sheet, &stack.openai)?;

    let thread = uuid()?;
    let Some(events) = the_run(&stack, sheet, &thread, &catalog)? else {
        return Ok(());
    };
    kept(sheet, &thread, &files, &events)?;
    in_the_log(&stack, sheet, &thread, &files)?;
    the_surface(sheet, &files, &events, &catalog)?;
    the_calls(&stack, sheet, &files)?;
    served(&stack, sheet, &thread, &files)?;
    served_svg(&stack, sheet, &thread, &files.svg)?;
    not_served(&stack, sheet, &thread, &files)?;
    if another_thread(&stack, sheet, &thread, &files.png)? {
        the_model(&stack, sheet)?;
    }
    Ok(())
}

fn the_agents(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let agents = stack.rpc.call("listAgents", &[])?;
    if !agents.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&agents.error, 300),
            agents.body
        ));
        return Ok(false);
    }
    for agent in ["coder-share", "chat"] {
        if !holds(&agents.body, &[("a", agent)], "any(.[]; .id == $a)")? {
            sheet.bad(&format!(
                "listAgents does not list {agent} (agents: {}): is this the app profile of compose.yaml, with dev/agents.yaml?",
                jq(&["-c", "[.[].id]"], &agents.body)?.1
            ));
            return Ok(false);
        }
        sheet.ok(&format!("listAgents lists {agent}"));
    }
    Ok(true)
}

/// The run that makes the files: the events of the thread, `None` when it was not accepted.
fn the_run(
    stack: &Stack,
    sheet: &mut Sheet,
    thread: &str,
    catalog: &Catalog,
) -> Result<Option<String>> {
    sheet.say(format!("thread {thread}"));
    sheet.say("");
    sheet.say(format!(
        "run: [mock:share] with the screen's catalog (version {})",
        catalog.version
    ));
    let text =
        "[mock:share] make me a small chart as an SVG, a picture and a report, and show them to me";
    let input = message_input(thread, text, &catalog.props()?)?;
    let Some(run) = stack.stream(sheet, "run", "coder-share", thread, &input)? else {
        return Ok(None);
    };
    sheet.check(
        run.outcome == "success",
        "the run stream ended with RUN_FINISHED (success)",
        &format!(
            "the run stream ended with '{}', want RUN_FINISHED (success)",
            or_none(&run.outcome, "no terminal event")
        ),
    );
    sheet.check(
        run.state == "done",
        "the thread ended done (no gate, and no pull request was asked for)",
        &format!(
            "the thread ended '{}' (after at most {}s), want done",
            or_none(&run.state, "unknown"),
            stack.timeout
        ),
    );
    if run.state != "done" {
        why(sheet, &run.events)?;
    }
    let mut rest = run.said.as_str();
    let named = ["chart.svg", "square.png", "report.json"]
        .iter()
        .all(|name| {
            rest.split_once(name)
                .map(|(_, after)| rest = after)
                .is_some()
        });
    sheet.check(
        named,
        "the answer names the three files",
        &format!(
            "the answer does not name chart.svg, square.png and report.json: '{}'",
            run.said
        ),
    );
    Ok(Some(run.events))
}

/// The frames of the files: one entry per file, by the artifact's message id (a snapshot may be sent
/// again), in the order they came.
fn kept(sheet: &mut Sheet, thread: &str, files: &Files, events: &str) -> Result<()> {
    let (ok, frames) = jq(
        &[
            "-c",
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "vymalo.artifact")]
  | reduce .[] as $f ([]; if any(.[]; .messageId == $f.messageId) then . else . + [$f] end) | map(.content)"#,
        ],
        events,
    )?;
    let frames = if ok { frames } else { "[]".into() };
    let count = taken(&frames, &["-r", "length"])?;
    let shown = jq(
        &["-c", r#"map([.name, .kind, .sha256 // .uri // "-"])"#],
        &frames,
    )?
    .1;
    sheet.check(
        count == "3",
        "the thread's frames hold exactly three file artifacts (vymalo.artifact)",
        &format!("the thread's frames hold {count} vymalo.artifact activities, want 3: {shown}"),
    );
    for made in files.all() {
        let Made {
            title,
            file,
            media,
            preview,
            sha,
            size,
        } = made;
        let want = format!(
            "file|/api/threads/{thread}/artifacts/{sha}|{sha}|{size}|{file}|{media}|{preview}"
        );
        let got = with(
            &frames,
            &[("n", title)],
            r#"map(select(.name == $n)) | first // {}
            | [.kind, .href, .sha256, (.size | tostring), .filename, .mimeType, .preview] | map(. // "-") | join("|")"#,
        )?;
        sheet.check(
            got == want,
            &format!("frame {title}: kind file, href /api/threads/<thread>/artifacts/<sha256> with the same hash, {size} bytes, {file}, {media}, preview {preview}"),
            &format!("frame {title}: kind|href|sha256|size|filename|mimeType|preview is '{got}', want '{want}'"),
        );
    }
    let order = jqr(r#"map(.name) | join(",")"#, &frames)?;
    sheet.check(
        order == "Chart,Square,Report",
        "the files arrived in the order they were shared (Chart, Square, Report)",
        &format!("the files arrived as '{order}', want Chart,Square,Report"),
    );
    Ok(())
}

fn in_the_log(stack: &Stack, sheet: &mut Sheet, thread: &str, files: &Files) -> Result<()> {
    let export = stack.rpc.export(thread)?;
    sheet.check(
        export.ok(),
        "exportThread",
        &format!(
            "exportThread {thread}: {} {}",
            head(&export.error, 300),
            head(&export.body, 300)
        ),
    );
    let log = if export.ok() {
        export.body
    } else {
        r#"{"events":[]}"#.into()
    };
    let (ok, errors) = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind == "error") | .data.message // .data] | map(tostring | .[0:120])"#,
        ],
        &log,
    )?;
    sheet.check(
        ok && errors == "[]",
        "the log holds no error (a file that could not be kept, or one over a limit, would be one)",
        &format!(
            "the log holds errors: {}",
            if ok { errors.as_str() } else { "?" }
        ),
    );
    let (ok, logged) = jq(
        &[
            "-c",
            r#"[.events[] | select(.kind == "artifact" and .data.file != null)]"#,
        ],
        &log,
    )?;
    let logged = if ok { logged } else { "[]".into() };
    let names = jqr(
        r#"map(.data.name + ":" + .data.file.sha256) | join(",")"#,
        &logged,
    )?;
    let want = files.joined(|made| format!("{}:{}", made.title, made.sha));
    sheet.check(
        names == want,
        "the log holds exactly three artifact events with a file: the same names and hashes, once each",
        &format!("the log's artifacts with a file: {names}, want {want}"),
    );
    // The bytes never reach the log.
    let first = jq(&["-c", ".[0].data"], &logged)?.1;
    sheet.check(
        holds(
            &logged,
            &[],
            "all(.[]; .data.text == null and .data.raw == null and .data.uri == null and ((.data | tojson | length) < 600))",
        )?,
        "an artifact event of the log is a reference (name, type, sha256, size, file name), with no bytes, text or link",
        &format!("an artifact event of the log holds more than a reference: {}", head(&first, 400)),
    );
    Ok(())
}

/// The files are in the thread before the surface that places them.
fn the_surface(sheet: &mut Sheet, files: &Files, events: &str, catalog: &Catalog) -> Result<()> {
    let surface_at = jqr(
        r#"[to_entries[] | select(.value.type == "ACTIVITY_SNAPSHOT" and .value.activityType == "a2ui-surface") | .key] | first // empty"#,
        events,
    )?;
    let surface = Surface::of(events)?;
    sheet.check(
        surface.count == "1",
        "exactly one a2ui-surface",
        &format!(
            "{} a2ui-surface activities, want exactly one",
            surface.count
        ),
    );
    for made in [&files.svg, &files.png] {
        let at = with(
            events,
            &[("sha", &made.sha)],
            r#"[to_entries[] | select(.value.type == "ACTIVITY_SNAPSHOT" and .value.activityType == "vymalo.artifact" and .value.content.sha256 == $sha) | .key] | first // empty"#,
        )?;
        let first = match (at.parse::<u64>(), surface_at.parse::<u64>()) {
            (Ok(file), Ok(surface)) => file < surface,
            _ => false,
        };
        let file = made.file;
        sheet.check(
            first,
            &format!("{file} is in the thread (frame {at}) before the surface that places it (frame {surface_at})"),
            &format!(
                "{file}: its artifact frame is at '{}' and the surface at '{}', want the file first",
                or_none(&at, "none"),
                or_none(&surface_at, "none")
            ),
        );
    }
    surface.is_drawn_by(sheet, "", &catalog.id)?;
    let Surface {
        components, kinds, ..
    } = &surface;
    let images = jqr(
        r#"[.[] | select(.component == "Image") | .artifact] | sort | join(",")"#,
        components,
    )?;
    let mut want = [files.svg.sha.as_str(), files.png.sha.as_str()];
    want.sort_unstable();
    sheet.check(
        images == want.join(","),
        &format!("the surface holds two Images, of the SVG and of the PNG, by their sha256 (components: {kinds})"),
        &format!(
            "the surface's Images are '{images}', want the hashes of chart.svg and square.png (components: {})",
            or_none(kinds, "none")
        ),
    );
    let shown = jq(
        &["-c", r#"[.[] | select(.component == "Image")]"#],
        components,
    )?
    .1;
    sheet.check(
        holds(
            components,
            &[],
            r#"[.[] | select(.component == "Image")] | length == 2 and all(.[]; (.alt | length > 0) and (has("url") | not) and (has("src") | not))"#,
        )?,
        "each Image has an alt and names no URL",
        &format!("an Image has no alt or names a URL: {}", head(&shown, 400)),
    );
    sheet.check(
        holds(
            components,
            &[("sha", &files.json.sha)],
            r#"map(select(.component == "Image" and .artifact == $sha)) | length == 0"#,
        )?,
        "the JSON report is not drawn as an Image (it is only a file)",
        "the surface places report.json as an Image",
    );
    Ok(())
}

/// What the last request that holds a tool result for `call` says it was: a `function_call_output`
/// item on the Responses wire the coder speaks (adam-rs ADR 0097), a `tool` message on Chat
/// Completions.
fn tool_result(requests: &str, call: &str) -> Result<String> {
    with(
        requests,
        &[("id", call)],
        r#"[.[] | ((.body.messages // [])[] | select(.role == "tool" and .tool_call_id == $id) | .content),
    ((.body.input // [])[] | select(.type == "function_call_output" and .call_id == $id) | .output)] | last // empty"#,
    )
}

/// What the coder's model was offered, and how its calls were answered.
fn the_calls(stack: &Stack, sheet: &mut Sheet, files: &Files) -> Result<()> {
    let requests = stack.requests()?;
    // The allowed set of the first request (`tool_choice` `allowed_tools`, adam-rs ADR 0097 decision
    // 4: the tools array of a run is fixed and a restriction narrows the choice), else its `tools`.
    let offered = of(
        &requests,
        &[
            "-r",
            r#".[0].body | (if (.tool_choice | type) == "object" and .tool_choice.type == "allowed_tools" then .tool_choice.tools else (.tools // []) end)
  | [.[] | (.name // .function.name)] | join(" ")"#,
        ],
    )?;
    for tool in [
        "start_scratch",
        "write_file",
        "run",
        "share_file",
        "ui_catalog",
        "show",
    ] {
        sheet.check(
            offered.split(' ').any(|name| name == tool),
            &format!("the model was offered {tool}"),
            &format!(
                "the model was not offered {tool} (tools: {}): is the image pinned in compose.yaml an adam-rs commit with share_file (0e44c14 or later)?",
                or_none(&offered, "none")
            ),
        );
    }
    let calls = ["sh-call-5", "sh-call-6", "sh-call-7"];
    for (call, made) in calls.into_iter().zip(files.all()) {
        shared(sheet, &requests, call, made)?;
    }
    let show = tool_result(&requests, "sh-call-9")?;
    sheet.check(
        show.contains("Shown to the person"),
        "show was accepted (\"Shown to the person.\"): the screen's catalog took both Images",
        &format!(
            "the result of show (sh-call-9) is '{}', want \"Shown to the person.\"",
            head(&show, 300)
        ),
    );
    let catalog = tool_result(&requests, "sh-call-8")?;
    sheet.check(
        catalog.contains("Image"),
        "ui_catalog told the model the screen has Image",
        &format!(
            "the result of ui_catalog (sh-call-8) names no Image: '{}'",
            head(&catalog, 300)
        ),
    );
    Ok(())
}

/// The answer of one `share_file`. An image's line goes on with how to show it (adam-rs ADR 0033): by
/// its file name, never a path; how to use it as a picture of an option, by its sha256; and how a
/// `show` block's `Image` names it (`Artifact::shared_line`).
fn shared(sheet: &mut Sheet, requests: &str, call: &str, made: &Made) -> Result<()> {
    let Made {
        file,
        media,
        sha,
        size,
        ..
    } = made;
    let start = format!("Shared {file} ({size} bytes, {media}).");
    let want = if media.starts_with("image/") {
        format!(
            r#"{start} To show it in your answer, write ![description]({file}). To attach it to an option of a `questions` question, pass attachments [{{sha256: "{sha}"}}]. In a `show` block, an `Image` names it: {{component: "Image", artifact: "{sha}", alt}}."#
        )
    } else {
        start.clone()
    };
    let got = tool_result(requests, call)?;
    let made_png = tool_result(requests, "sh-call-4")?;
    sheet.check(
        got.starts_with(&start),
        &format!("share_file {file} was answered \"{start}\" (the start of the line)"),
        &format!(
            "the result of share_file {file} ({call}) is '{}', want it to start with '{start}' (the result of the run that made square.png, sh-call-4: '{}')",
            head(&got, 300),
            head(&made_png, 300)
        ),
    );
    sheet.check(
        got == want,
        &format!("and it is the whole line: \"{want}\""),
        &format!(
            "the result of share_file {file} ({call}) is '{}', want '{want}'",
            head(&got, 300)
        ),
    );
    Ok(())
}

/// What every inline answer of a file carries. What the HTTP headers of the old route said, the head
/// of the file stream says (ADR 0133). `nosniff` and the sandboxing Content-Security-Policy were for
/// a browser that navigates to the file: a file is never a page now, so the head does not carry them.
fn head_of(sheet: &mut Sheet, made: &Made, answer: &File, size: usize) -> Result<()> {
    let label = format!("readArtifact {}", made.file);
    let media = field(answer, "mediaType")?;
    sheet.check(
        media.starts_with(made.media),
        &format!("{label}: the media type is {media}"),
        &format!("{label}: the media type is '{media}', want {}", made.media),
    );
    let (kind, said) = (field(answer, "kind")?, field(answer, "size")?);
    sheet.check(
        kind == "head" && said == size.to_string(),
        &format!("{label}: the head is a head (no redirect) and its size is {size}"),
        &format!(
            "{label}: the head says kind '{kind}' and size '{said}', want a head of {size} bytes"
        ),
    );
    let disposition = field(answer, "contentDisposition")?;
    sheet.check(
        disposition.starts_with("inline"),
        &format!("{label}: the disposition is {disposition}"),
        &format!("{label}: the disposition is '{disposition}', want inline"),
    );
    let cache = field(answer, "cacheControl")?;
    sheet.check(
        cache.contains("private") && cache.contains("immutable"),
        &format!("{label}: cacheControl is private and immutable ({cache})"),
        &format!("{label}: cacheControl is '{cache}', want private, immutable"),
    );
    let (etag, sha) = (field(answer, "etag")?, &made.sha);
    sheet.check(
        etag == format!("\"{sha}\""),
        &format!("{label}: the etag is the hash"),
        &format!("{label}: the etag is '{etag}', want \"{sha}\""),
    );
    Ok(())
}

fn is_attachment(disposition: &str, file: &str) -> bool {
    disposition
        .strip_prefix("attachment")
        .is_some_and(|rest| rest.contains(&format!("filename=\"{file}\"")))
}

/// The PNG and the JSON: the bytes are the file's.
fn served(stack: &Stack, sheet: &mut Sheet, thread: &str, files: &Files) -> Result<()> {
    for made in [&files.png, &files.json] {
        let (file, sha, size) = (made.file, &made.sha, made.size);
        let answer = stack.get(thread, sha, None)?;
        if answer.code == "200" {
            sheet.ok(&format!("readArtifact {file}: 200"));
            head_of(sheet, made, &answer, size)?;
            let (got, hash) = (answer.bytes.len(), sha256(&answer.bytes)?);
            sheet.check(
                hash == *sha && got == size,
                &format!("readArtifact {file}: the body is {size} bytes and its SHA-256 is the hash"),
                &format!("readArtifact {file}: the body is {got} bytes with SHA-256 {hash}, want {size} bytes and {sha}"),
            );
        } else {
            sheet.bad(&format!(
                "readArtifact {file}: status {}, want 200 ({})",
                answer.code,
                head(&answer.head, 200)
            ));
        }
        let answer = stack.get(thread, sha, Some("true"))?;
        let hash = sha256(&answer.bytes)?;
        if answer.code == "200" && hash == *sha {
            let disposition = field(&answer, "contentDisposition")?;
            sheet.check(
                is_attachment(&disposition, file),
                &format!("readArtifact {file} download: an attachment named {file}, the same bytes"),
                &format!("readArtifact {file} download: the disposition is '{disposition}', want an attachment named {file}"),
            );
        } else {
            sheet.bad(&format!("readArtifact {file} download: status {} and body SHA-256 {hash}, want 200 and {sha}", answer.code));
        }
    }
    Ok(())
}

/// Whether an SVG still holds a script, an `on*` attribute or a marker the coder put in.
fn is_active(svg: &str) -> bool {
    let lower = svg.to_ascii_lowercase();
    let handler = |(at, _): (usize, &str)| {
        let before = lower[..at].chars().next_back();
        let rest = &lower[at + 2..];
        let name = rest.find(|c: char| !c.is_ascii_lowercase());
        before.is_some_and(char::is_whitespace)
            && name.is_some_and(|end| end > 0 && rest[end..].trim_start().starts_with('='))
    };
    lower.contains("<script") || svg.contains("mock-xss") || lower.match_indices("on").any(handler)
}

/// The SVG: inline it is sanitized, as a download it is what the coder made.
fn served_svg(stack: &Stack, sheet: &mut Sheet, thread: &str, svg: &Made) -> Result<()> {
    let sha = &svg.sha;
    let answer = stack.get(thread, sha, None)?;
    if answer.code == "200" {
        sheet.ok("readArtifact chart.svg: 200");
        head_of(sheet, svg, &answer, answer.bytes.len())?;
        let text = String::from_utf8_lossy(&answer.bytes);
        let shown = head(&text, 400);
        sheet.check(
            !is_active(&text),
            "readArtifact chart.svg: the inline SVG holds no <script, no on* attribute and none of the markers the coder put in",
            &format!("readArtifact chart.svg: the inline SVG still holds a script, an event handler or a marker of the coder's: {shown}"),
        );
        sheet.check(
            ["<rect", "<circle", "<svg"]
                .iter()
                .all(|shape| text.contains(shape)),
            "readArtifact chart.svg: the drawing is kept (svg, rect, circle)",
            &format!("readArtifact chart.svg: the sanitized SVG lost its drawing: {shown}"),
        );
        sheet.check(
            sha256(&answer.bytes)? != *sha,
            "readArtifact chart.svg: the inline bytes are not the file's (sanitized, not passed through)",
            "readArtifact chart.svg: the inline body is byte for byte the file the coder made, with its script: it was not sanitized",
        );
    } else {
        sheet.bad(&format!(
            "readArtifact chart.svg: status {}, want 200 ({})",
            answer.code,
            head(&answer.head, 200)
        ));
    }
    let answer = stack.get(thread, sha, Some("true"))?;
    let hash = sha256(&answer.bytes)?;
    if answer.code != "200" || hash != *sha {
        sheet.bad(&format!("readArtifact chart.svg download: status {} and body SHA-256 {hash}, want 200 and the file's {sha}", answer.code));
        return Ok(());
    }
    let disposition = field(&answer, "contentDisposition")?;
    sheet.check(
        is_attachment(&disposition, "chart.svg"),
        "readArtifact chart.svg download: an attachment named chart.svg, the original bytes (SHA-256 is the hash)",
        &format!("readArtifact chart.svg download: the disposition is '{disposition}', want an attachment named chart.svg"),
    );
    let (kind, media, size) = (
        field(&answer, "kind")?,
        field(&answer, "mediaType")?,
        field(&answer, "size")?,
    );
    sheet.check(
        kind == "head" && media == "image/svg+xml" && size == answer.bytes.len().to_string(),
        "readArtifact chart.svg download: a head of image/svg+xml with the size of the original bytes",
        &format!("readArtifact chart.svg download: the head says kind '{kind}', type '{media}', size '{size}'"),
    );
    Ok(())
}

fn not_served(stack: &Stack, sheet: &mut Sheet, thread: &str, files: &Files) -> Result<()> {
    let png = files.png.sha.as_str();
    let zeros = "0".repeat(64);
    stack.not_found(
        sheet,
        "a hash this thread holds no file for",
        thread,
        &zeros,
    )?;
    stack.not_found(sheet, "a thread that does not exist", &uuid()?, png)?;
    stack.not_found(
        sheet,
        "a hash in capital letters",
        thread,
        &png.to_ascii_uppercase(),
    )?;
    stack.not_found(sheet, "a hash that is not 64 digits", thread, &png[..63])?;
    let answer = stack.get(thread, png, Some("\"maybe\""))?;
    refused(
        sheet,
        "a download value that is not 0, 1, true or false (the old 400)",
        &answer,
        invalid(&answer.code),
        "invalid",
    );

    // The owner's own request for the same file is the control, so that a failure points at the
    // method and not at the 404.
    let control = stack.get(thread, png, None)?;
    if control.code != "200" || sha256(&control.bytes)? != png {
        sheet.bad(&format!(
            "the control failed: the owner's request got status {} and SHA-256 '{}', want {png}; so the other user's 404 proves nothing ({})",
            control.code,
            sha256(&control.bytes)?,
            head(&control.head, 300)
        ));
        return Ok(());
    }
    sheet.ok("the owner's request for square.png (the control) is served");
    let email = &stack.other_email;
    let answer = read(&stack.other, thread, png, None)?;
    sheet.check(
        answer.code == "404",
        &format!("another user ({email}) asking for the same file gets a not_found (404)"),
        &format!(
            "another user ({email}) asking for the same file got {}, want 404 ({})",
            answer.code,
            head(&answer.head, 300)
        ),
    );
    let answer = read(&stack.other, thread, &files.svg.sha, Some("true"))?;
    sheet.check(
        answer.code == "404",
        "another user asking for the download of chart.svg gets a not_found (404) too",
        &format!(
            "another user asking for the download of chart.svg got {}, want 404",
            answer.code
        ),
    );
    Ok(())
}

/// The same person's other thread: a hash is no capability, the file belongs to the thread in the
/// call. False when its run was not accepted.
fn another_thread(stack: &Stack, sheet: &mut Sheet, first: &str, png: &Made) -> Result<bool> {
    let thread = uuid()?;
    sheet.say("");
    sheet.say(format!(
        "another thread of the same person (chat, \"hi\"): {thread}"
    ));
    let input = message_input(&thread, "hi", "{}")?;
    let Some(run) = stack.stream(sheet, "the other thread", "chat", &thread, &input)? else {
        return Ok(false);
    };
    sheet.check(
        ["done", "blocked"].contains(&run.state.as_str()),
        &format!("the other thread ended {}", run.state),
        &format!(
            "the other thread ended '{}' (after at most {}s), want done",
            or_none(&run.state, "unknown"),
            stack.timeout
        ),
    );
    stack.not_found(
        sheet,
        &format!("the hash of {first}'s square.png asked of the person's other thread"),
        &thread,
        &png.sha,
    )?;
    Ok(true)
}

fn the_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    sheet.say("");
    let requests = stack.requests()?;
    let total = taken(
        &requests,
        &[
            "-r",
            r#"[.[] | select(.body | tojson | contains("[mock:share]"))] | length"#,
        ],
    )?;
    let errors = taken(
        &requests,
        &["-r", "[.[] | select(.status != 200)] | length"],
    )?;
    sheet.check(
        total.parse::<u64>().is_ok_and(|n| n >= 10) && errors == "0",
        &format!("the coder's model answered all {total} requests of the script without an error"),
        &format!("the model mock got {total} [mock:share] requests, {errors} of them not answered 200 (want at least 10 and no error)"),
    );
    all_matched(sheet, "mock-openai", &stack.openai)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_OPENAI_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run(&env, &root(), sheet)
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"coder-share"},{"id":"chat"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
            } else if path.ends_with("readArtifact") {
                r#"[{"kind":"head","mediaType":"image/png"},{"kind":"data","data":[60]}]"#
            } else {
                r#"{"state":"failed"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        for line in [
            "FAIL the thread ended 'failed'",
            "FAIL readArtifact square.png: the body is 1 bytes",
            "FAIL a thread that does not exist: status 200, want 404",
            "FAIL the control failed",
            "artifact e2e FAILED",
        ] {
            assert!(
                sheet.lines.iter().any(|l| l.starts_with(line)),
                "{line}: {:?}",
                sheet.lines
            );
        }
        Ok(())
    }

    #[test]
    fn a_stack_that_never_answers_fails_at_the_time_limit() -> Result<()> {
        let started = Instant::now();
        assert_eq!(scenario(&silent()?, &mut Sheet::new())?, 1);
        assert!(started.elapsed() < Duration::from_secs(10));
        Ok(())
    }

    #[test]
    fn an_svg_with_a_handler_is_active() {
        for svg in [
            "<svg><SCRIPT/></svg>",
            "<svg ONload = 'x'>",
            "<rect\nonclick='x'/>",
            "<text>mock-xss</text>",
        ] {
            assert!(is_active(svg), "{svg}");
        }
        for svg in [
            "<svg><rect/><circle/></svg>",
            "<text>on = off, one on two</text>",
            "<a icon='x'/>",
        ] {
            assert!(!is_active(svg), "{svg}");
        }
    }
}
