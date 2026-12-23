//! The researcher answers with cards and a graph (MVP slice 4, ADR 0023, ADR 0075): the screen's UI
//! catalog (the web's, a `ui-catalog/v2` document with `Cards` and `Mermaid`) goes to the researcher
//! with the first message, the researcher searches, reads which components the screen has, and
//! answers with ONE A2UI v1.0 surface beside its words: a Text, a Cards of the three sources it found
//! and a Mermaid graph, under the screen's own catalogId.
//!
//! The scenario speaks AG-UI as the web does and sends the catalog the web ships
//! (`forwardedProps["vymalo.uiCatalog"]`). The researcher's model is `mock-researcher`
//! (dev/wiremock/model/mappings/researcher-cards.json): a question that carries `[mock:cards]` makes
//! it call `search__web_search` ("async programming", whose results the mock web search keeps under
//! the keyword `async`), `ui_catalog`, `show` and then answer in words that name the three links. The
//! checks:
//! * the screen's catalog is a `ui-catalog/v2` document and what its lock says; the researcher is
//!   listed and its card lists A2UI v1.0 (with inline catalogs), ui-catalog/v2 and thread-tools/v1;
//! * RUN 1, with the catalog: `done`; one agent message that names the three links; exactly one
//!   `a2ui-surface` with the components above; the thread's state holds the screen's catalog; one
//!   search; the model was offered `search__web_search`, `ui_catalog` and `show` (not
//!   `get_ui_catalog`: one catalog tool), its log says it could list the thread tools, and its calls
//!   were answered;
//! * RUN 2, the same thread from an OLDER screen, which sends no catalog
//!   (docs/api/ui-catalog-v2.md): no `ui_catalog` is added to the log, the thread keeps its catalog,
//!   and the run ends in words that name the links;
//! * RUN 3, a new thread from a screen still on a catalog without `Cards` and `Mermaid` (the shipped
//!   one minus those two, one version down): the model's `show` is refused, and the researcher
//!   answers in words only;
//! * the researcher's model mock answered every request.
//!
//! Variables: `BASE_URL` (http://127.0.0.1:${EDGE_PORT:-8080}), `AUTH_EMAIL` (dev@example.com),
//! `MOCK_MODEL_URL` (http://127.0.0.1:${MOCK_MODEL_PORT:-8094}), `MOCK_MCP_SEARCH_URL`
//! (http://127.0.0.1:${MOCK_MCP_SEARCH_PORT:-8096}), `RESEARCHER_URL`
//! (http://127.0.0.1:${RESEARCHER_PORT:-8098}, only to read its card), `CATALOG_FILE` and
//! `CATALOG_LOCK` (the web's catalog.json and catalog.lock.json), `SEARCH_RESULTS`
//! (dev/mock-mcp-search/results.json), `TIMEOUT` (120, the seconds to wait for a run to end),
//! `RPC_TIMEOUT`.
//!
//! It EMPTIES the request journal of `mock-model` and the call journal of `mock-mcp-search` first.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use super::delete::sha256;
use super::docker::Docker;
use super::rpc::{Arg, Rpc, auth_header, events_of, frames_code};
use super::talk::{all_matched, answered, holds, or_none, outcome, said_live, why, with};
use super::{
    Env, Sheet, Stop, empty_journal, empty_search_journal, fetch, finished, head, jq, jq_or, jqr,
    message_input, of, taken, uuid, wait_stopped,
};
use crate::util::TempDir;

const A2UI: &str = "https://a2ui.org/a2a-extension/a2ui/v1.0";
const UI_CATALOG: &str = "https://agents.vymalo.com/a2a/extensions/ui-catalog/v2";
const THREAD_TOOLS: &str = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
const SHOWN: &str = "Shown to the person";

pub(super) fn run(env: &Env, root: &Path, sheet: &mut Sheet) -> Result<i32> {
    run_with(env, root, sheet, &Docker::of(vec!["docker".into()]))
}

fn run_with(env: &Env, root: &Path, sheet: &mut Sheet, docker: &Docker) -> Result<i32> {
    let body = body(env, root, sheet, docker);
    finished(sheet, body, "cards e2e")
}

/// A catalog as a screen sends it: the document, and the `{version, digest}` of its lock.
pub(super) struct Catalog {
    pub document: String,
    pub id: String,
    pub version: String,
    pub digest: String,
}

impl Catalog {
    /// The screen's catalog (`CATALOG_FILE`) and its lock (`CATALOG_LOCK`), and any of `others` that
    /// must be there too; exit 1 when a file is not. `means` ends the words that say so.
    pub fn of(
        env: &Env,
        root: &Path,
        sheet: &mut Sheet,
        others: &[PathBuf],
        means: &str,
    ) -> Result<Self> {
        let dir = root.join("web/src/features/chat/lib/a2ui/catalog");
        let path = |name: &str, default: &str| {
            env.get(name)
                .map_or_else(|| dir.join(default), PathBuf::from)
        };
        let file = path("CATALOG_FILE", "catalog.json");
        let lock = path("CATALOG_LOCK", "catalog.lock.json");
        for path in [&file, &lock].into_iter().chain(others) {
            if !path.is_file() {
                sheet.bad(&format!("{} does not exist ({means})", path.display()));
                return Err(Stop(1).into());
            }
        }
        let read = |path: &Path| {
            std::fs::read_to_string(path).with_context(|| format!("read {}", path.display()))
        };
        let (document, lock) = (read(&file)?, read(&lock)?);
        Ok(Self {
            id: taken(&document, &["-r", ".catalogId"])?,
            version: taken(&lock, &["-r", ".version"])?,
            digest: taken(&lock, &["-r", ".digest"])?,
            document,
        })
    }

    /// The check that the catalog can be drawn by A2UI v1.0; whether it can.
    pub fn is_v2(&self, sheet: &mut Sheet) -> Result<bool> {
        let protocol = jqr(r#".protocolVersion // "nothing""#, &self.document)?;
        sheet.check(
            protocol == "1.0",
            "the screen's catalog is a ui-catalog/v2 document (protocolVersion \"1.0\")",
            &format!("the screen's catalog says protocolVersion '{protocol}', want \"1.0\": a v0.9 catalog cannot be drawn by A2UI v1.0 (docs/api/ui-catalog-v2.md)"),
        );
        Ok(protocol == "1.0")
    }

    /// The `forwardedProps` of a message from a screen that has this catalog.
    pub fn props(&self) -> Result<String> {
        taken(
            &self.document,
            &[
                "-c",
                "--argjson",
                "version",
                &self.version,
                "--arg",
                "digest",
                &self.digest,
                r#"{"vymalo.uiCatalog": {catalogId: .catalogId, version: $version, digest: $digest, catalog: .}}"#,
            ],
        )
    }

    /// The thread's state names it: `<catalogId> <version> <digest>`.
    fn name(&self) -> String {
        format!("{} {} {}", self.id, self.version, self.digest)
    }
}

/// "sha256:" and the hash of the canonical JSON: keys sorted, no whitespace, no trailing newline. For
/// a catalog (ASCII keys, integers) this is what the web computes (docs/api/ui-catalog-v2.md,
/// "Digest").
fn canonical_digest(document: &str) -> Result<String> {
    let canonical = taken(document, &["-cS", "."])?;
    Ok(format!("sha256:{}", sha256(canonical.as_bytes())?))
}

struct Stack<'a> {
    rpc: Rpc,
    model: String,
    search: String,
    researcher: String,
    timeout: u64,
    docker: &'a Docker,
    /// When this run began: the agent's log is read from here on.
    started: String,
    /// The links the mock search returns for the model's query: what the cards must carry.
    links: Vec<String>,
}

/// One run, read to its end.
struct Run {
    outcome: String,
    /// The state the thread ended in; empty when it was never read.
    state: String,
    /// The words the researcher spoke in this run.
    said: String,
    /// How many assistant messages this run's stream held.
    messages: String,
    /// Every event of the thread so far, a JSON array.
    events: String,
}

impl Stack<'_> {
    /// Runs one message of the researcher and waits for the run to end; `None` when it was not
    /// accepted (said).
    fn stream(
        &self,
        sheet: &mut Sheet,
        thread: &str,
        label: &str,
        text: &str,
        props: &str,
    ) -> Result<Option<Run>> {
        let deadline = Instant::now() + Duration::from_secs(self.timeout);
        let reply = self.rpc.frames(
            "runAgent",
            &[
                Arg::Text("agentId", "researcher"),
                Arg::Json("body", &message_input(thread, text, props)?),
            ],
            Some(self.timeout),
        )?;
        let code = frames_code(&reply);
        if code != "200" {
            sheet.bad(&format!(
                "{label}: runAgent researcher answered HTTP {code}: {} {}",
                head(&reply.error, 300),
                head(&reply.body, 400)
            ));
            return Ok(None);
        }
        let events = events_of(&reply.body)?;
        let said = said_live(&events)?;
        let messages = of(
            &events,
            &[
                "-rs",
                r#"[.[] | select(.type == "TEXT_MESSAGE_START" and .role == "assistant")] | length"#,
            ],
        )?;
        let outcome = outcome(&events)?;
        let state = wait_stopped(&self.rpc, thread, Duration::from_secs(2), deadline)?;
        let events = self.rpc.log_of(thread)?;
        sheet.say(format!(
            "{label}: the researcher said: {}",
            or_none(&said, "<nothing>")
        ));
        Ok(Some(Run {
            outcome,
            state,
            said,
            messages,
            events,
        }))
    }

    /// The checks that the run ended well, as an answer.
    fn ended_done(&self, sheet: &mut Sheet, label: &str, run: &Run) -> Result<()> {
        sheet.check(
            run.outcome == "success",
            &format!("{label}: the run stream ended with RUN_FINISHED (success)"),
            &format!(
                "{label}: the run stream ended with '{}', want RUN_FINISHED (success)",
                or_none(&run.outcome, "no terminal event")
            ),
        );
        if run.state == "done" {
            sheet.ok(&format!("{label}: the thread ended done"));
            Ok(())
        } else {
            self.not_done(sheet, label, run)
        }
    }

    fn not_done(&self, sheet: &mut Sheet, label: &str, run: &Run) -> Result<()> {
        sheet.bad(&format!(
            "{label}: the thread ended '{}' (after at most {}s), want done",
            or_none(&run.state, "unknown"),
            self.timeout
        ));
        why(sheet, &run.events)
    }

    fn names_the_links(&self, sheet: &mut Sheet, label: &str, said: &str) {
        for url in &self.links {
            sheet.check(
                said.contains(url),
                &format!("{label}: the words name {url}"),
                &format!("{label}: the words do not name {url}"),
            );
        }
    }

    /// The check that the thread's log holds one `ui_catalog` event.
    fn one_catalog(&self, sheet: &mut Sheet, thread: &str, label: &str, ok: &str) -> Result<()> {
        let export = self.rpc.export(thread)?;
        let logged = if export.ok() {
            jq(
                &[
                    "-c",
                    r#"[.events[] | select(.kind == "ui_catalog") | .data]"#,
                ],
                &export.body,
            )?
            .1
        } else {
            "null".into()
        };
        let count = jqr("length", &logged)?;
        let (read, versions) = jq(&["-c", "map(.version)"], &logged)?;
        sheet.check(
            count == "1",
            &format!("{label}: {ok}"),
            &format!(
                "{label}: the thread's log holds '{}' ui_catalog events, want one",
                if read { &versions } else { &logged }
            ),
        );
        Ok(())
    }

    fn requests(&self) -> Result<String> {
        answered(&self.model, "mock-researcher")
    }
}

/// The catalog the thread's state says it holds, in the last STATE_SNAPSHOT of its events.
fn held(events: &str) -> Result<String> {
    jqr(
        r#"[.[] | select(.type == "STATE_SNAPSHOT") | .snapshot.thread.uiCatalog // empty] | last // {}
         | [.catalogId, (.version | tostring), .digest] | join(" ")"#,
        events,
    )
}

/// What the last request that holds a tool message for `call` says it was.
fn tool_result(requests: &str, call: &str) -> Result<String> {
    with(
        requests,
        &[("id", call)],
        r#"[.[] | .body.messages // [] | .[] | select(.role == "tool" and .tool_call_id == $id) | .content] | last // empty"#,
    )
}

/// The `a2ui-surface` activities of a thread's events: how many surfaces, and the operations and the
/// components of the last snapshot, which holds all of the surface (`replace: true`).
pub(super) struct Surface {
    pub count: String,
    pub operations: String,
    pub components: String,
    /// The names of the components, space separated.
    pub kinds: String,
}

impl Surface {
    pub fn of(events: &str) -> Result<Self> {
        let count = jq_or(
            r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "a2ui-surface") | .messageId] | unique | length"#,
            events,
            "?",
        )?;
        let (ok, operations) = jq(
            &[
                "-c",
                r#"[.[] | select(.type == "ACTIVITY_SNAPSHOT" and .activityType == "a2ui-surface")] | last | .content.a2ui_operations // []"#,
            ],
            events,
        )?;
        let operations = if ok { operations } else { "[]".into() };
        let components = taken(
            &operations,
            &["-c", "[.[] | .updateComponents? // empty | .components[]?]"],
        )?;
        let kinds = taken(&components, &["-r", r#"map(.component) | join(" ")"#])?;
        Ok(Self {
            count,
            operations,
            components,
            kinds,
        })
    }

    /// The checks of the operations: the version each says, and the catalog the surface names.
    pub fn is_drawn_by(&self, sheet: &mut Sheet, label: &str, catalog: &str) -> Result<()> {
        let shown = head(&self.operations, 400);
        let versions = taken(
            &self.operations,
            &["-r", r#"map(.version // "none") | unique | join(" ")"#],
        )?;
        sheet.check(
            versions == "1.0",
            &format!("{label}every operation of the surface says \"version\": \"1.0\""),
            &format!(
                "{label}the operations say version '{}', want only \"1.0\" (operations: {shown})",
                or_none(&versions, "nothing")
            ),
        );
        let named = taken(
            &self.operations,
            &[
                "-r",
                "[.[] | .createSurface? // empty] | first | .catalogId // empty",
            ],
        )?;
        sheet.check(
            named == catalog,
            &format!("{label}createSurface names the screen's catalog ({catalog})"),
            &format!(
                "{label}createSurface names '{}', want {catalog} (operations: {shown})",
                or_none(&named, "nothing")
            ),
        );
        Ok(())
    }
}

fn body(env: &Env, root: &Path, sheet: &mut Sheet, docker: &Docker) -> Result<()> {
    let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let port = |name: &str, default: &str| format!("http://127.0.0.1:{}", env.or(name, default));
    let base = env.url("BASE_URL", &port("EDGE_PORT", "8080"));
    let header = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
    let results = env.get("SEARCH_RESULTS").map_or_else(
        || root.join("dev/mock-mcp-search/results.json"),
        PathBuf::from,
    );
    let catalog = Catalog::of(
        env,
        root,
        sheet,
        std::slice::from_ref(&results),
        "CATALOG_FILE, CATALOG_LOCK and SEARCH_RESULTS name the screen's catalog, its lock and the mock search's results",
    )?;
    let Some(old) = catalogs(sheet, &catalog)? else {
        return Ok(());
    };
    let found =
        std::fs::read_to_string(&results).with_context(|| format!("read {}", results.display()))?;
    let links = jqr(".keywords.async | map(.url) | .[]", &found)?;
    if links.is_empty() {
        sheet.bad(&format!(
            "{} has no keyword 'async' (dev/mock-mcp-search/results.json)",
            results.display()
        ));
        return Err(Stop(1).into());
    }
    let stack = Stack {
        rpc: Rpc::new(env, &base, header)?,
        model: env.url("MOCK_MODEL_URL", &port("MOCK_MODEL_PORT", "8094")),
        search: env.url("MOCK_MCP_SEARCH_URL", &port("MOCK_MCP_SEARCH_PORT", "8096")),
        researcher: env.url("RESEARCHER_URL", &port("RESEARCHER_PORT", "8098")),
        timeout: env.seconds("TIMEOUT", 120)?,
        docker,
        started: started.to_string(),
        links: links.lines().map(String::from).collect(),
    };
    if !the_agent(&stack, sheet)? {
        return Ok(());
    }
    empty_journal(sheet, &stack.model)?;
    empty_search_journal(sheet, &stack.search)?;

    let thread = uuid()?;
    sheet.say(format!("thread {thread}"));
    if run_1(&stack, sheet, &thread, &catalog)?
        && run_2(&stack, sheet, &thread, &catalog)?
        && run_3(&stack, sheet, &old)?
    {
        the_model(&stack, sheet)?;
    }
    Ok(())
}

/// The checks of the screen's catalog, and the catalog of a screen that was built before Cards and
/// Mermaid: the shipped one without them, one version down. `None` when the scenario cannot go on.
fn catalogs(sheet: &mut Sheet, catalog: &Catalog) -> Result<Option<Catalog>> {
    sheet.say(format!(
        "the screen's catalog: {}, version {}, {}",
        catalog.id, catalog.version, catalog.digest
    ));
    if !catalog.is_v2(sheet)? {
        return Ok(None);
    }
    let computed = canonical_digest(&catalog.document)?;
    sheet.check(
        computed == catalog.digest,
        "the lock matches the catalog (the digest computed here with jq and sha256sum is the lock's)",
        &format!("the lock says {}, the catalog's canonical form hashes to {computed} here (is catalog.lock.json out of date, or is this jq's canonical form not the web's?)", catalog.digest),
    );
    if !holds(
        &catalog.document,
        &[],
        r#".components | has("Cards") and has("Mermaid")"#,
    )? {
        sheet.bad("the shipped catalog has no Cards or no Mermaid: this scenario needs catalog version 3 or later");
        return Ok(None);
    }
    let document = taken(
        &catalog.document,
        &["del(.components.Cards, .components.Mermaid)"],
    )?;
    let version: i64 = catalog.version.parse().context("the lock's version")?;
    let old = Catalog {
        id: catalog.id.clone(),
        version: (version - 1).to_string(),
        digest: canonical_digest(&document)?,
        document,
    };
    sheet.say(format!(
        "an older screen's catalog: version {}, {} (without Cards and Mermaid)",
        old.version, old.digest
    ));
    Ok(Some(old))
}

/// The researcher is listed, and its card says what the scenario needs.
fn the_agent(stack: &Stack, sheet: &mut Sheet) -> Result<bool> {
    let agents = stack.rpc.call("listAgents", &[])?;
    if !agents.ok() {
        sheet.bad(&format!(
            "listAgents: {} {}",
            head(&agents.error, 300),
            agents.body
        ));
        return Ok(false);
    }
    if !holds(&agents.body, &[], r#"any(.[]; .id == "researcher")"#)? {
        sheet.bad(&format!(
            "listAgents does not list researcher (agents: {})",
            jq(&["-c", "[.[].id]"], &agents.body)?.1
        ));
        return Ok(false);
    }
    sheet.ok("listAgents lists researcher");

    let url = format!("{}/.well-known/agent-card.json", stack.researcher);
    let (code, card) = get(&url)?;
    if code != "200" {
        sheet.bad(&format!(
            "the researcher's card: GET {url} answered HTTP {} (is the researcher's port published? RESEARCHER_URL names it)",
            or_none(&code, "none")
        ));
        return Ok(true);
    }
    for uri in [A2UI, UI_CATALOG, THREAD_TOOLS] {
        let lists = holds(
            &card,
            &[("u", uri)],
            ".capabilities.extensions[]? | select(.uri == $u)",
        )?;
        sheet.check(
            lists,
            &format!("the researcher's card lists {uri}"),
            &format!("the researcher's card does not list {uri} (is the image pinned in compose.yaml an adam-rs commit with cards and Mermaid, c13ddf1 or later?)"),
        );
    }
    let inline = holds(
        &card,
        &[("u", A2UI)],
        ".capabilities.extensions[]? | select(.uri == $u) | .params.acceptsInlineCatalogs == true",
    )?;
    sheet.check(
        inline,
        "the A2UI entry of the card accepts inline catalogs",
        "the A2UI entry of the card does not say acceptsInlineCatalogs: true",
    );
    Ok(true)
}

/// The status and the body of a GET.
fn get(url: &str) -> Result<(String, String)> {
    let dir = TempDir::new("get")?;
    let file = dir.path().join("body");
    let out = std::process::Command::new("curl")
        .arg("-s")
        .arg("-o")
        .arg(&file)
        .args(["-w", "%{http_code}", "--max-time", "30", url])
        .output()
        .context("run curl")?;
    // No answer leaves no file.
    let body = std::fs::read(&file).unwrap_or_default();
    Ok((
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&body).into_owned(),
    ))
}

/// Cards and a graph on a screen that draws them.
fn run_1(stack: &Stack, sheet: &mut Sheet, thread: &str, catalog: &Catalog) -> Result<bool> {
    sheet.say("");
    sheet.say(format!(
        "run 1: [mock:cards] with the screen's catalog (version {})",
        catalog.version
    ));
    let text = "[mock:cards] what is async rust?";
    let Some(run) = stack.stream(sheet, thread, "run 1", text, &catalog.props()?)? else {
        return Ok(false);
    };
    stack.ended_done(sheet, "run 1", &run)?;
    sheet.check(
        run.messages == "1",
        "run 1: one agent message",
        &format!("run 1: {} agent messages, want one", run.messages),
    );
    stack.names_the_links(sheet, "run 1", &run.said);
    the_surface(stack, sheet, &run.events, catalog)?;
    let held = held(&run.events)?;
    sheet.check(
        held == catalog.name(),
        &format!(
            "run 1: the thread's state says it holds the screen's catalog (version {})",
            catalog.version
        ),
        &format!(
            "run 1: thread.uiCatalog is '{held}', want {}",
            catalog.name()
        ),
    );
    let calls = fetch(&format!("{}/__journal", stack.search))?;
    let count = jq_or(".calls | length", &calls, "?")?;
    let (read, shown) = jq(&["-c", ".calls"], &calls)?;
    sheet.check(
        count == "1",
        "run 1: mock-mcp-search got exactly one call",
        &format!(
            "run 1: mock-mcp-search got {count} calls, want exactly one ({})",
            if read { &shown } else { &calls }
        ),
    );
    let query = jqr(".calls[0].arguments.query // empty", &calls)?;
    sheet.check(
        query.contains("async"),
        &format!("run 1: the search was web_search for \"{query}\""),
        &format!(
            "run 1: the search query was '{}', want one that holds async",
            or_none(&query, "none")
        ),
    );
    what_the_model_saw(stack, sheet)?;
    stack.one_catalog(
        sheet,
        thread,
        "run 1",
        "the thread's log holds one ui_catalog event",
    )?;
    Ok(true)
}

fn the_surface(stack: &Stack, sheet: &mut Sheet, events: &str, catalog: &Catalog) -> Result<()> {
    let surface = Surface::of(events)?;
    sheet.check(
        surface.count == "1",
        "run 1: exactly one a2ui-surface",
        &format!(
            "run 1: {} a2ui-surface activities, want exactly one",
            surface.count
        ),
    );
    surface.is_drawn_by(sheet, "run 1: ", &catalog.id)?;
    let Surface {
        operations,
        components,
        kinds,
        ..
    } = &surface;
    sheet.check(
        holds(
            components,
            &[],
            r#"map(.component) | (index("Cards") != null) and (index("Mermaid") != null)"#,
        )?,
        &format!("run 1: the surface holds a Cards and a Mermaid (components: {kinds})"),
        &format!(
            "run 1: the surface holds '{}', want a Cards and a Mermaid (operations: {})",
            or_none(kinds, "nothing"),
            head(operations, 400)
        ),
    );
    let (_, cards) = jq(
        &[
            "-c",
            r#"[.[] | select(.component == "Cards")] | first // {}"#,
        ],
        components,
    )?;
    let urls = jqr("(.cards // []) | map(.url) | .[]", &cards)?;
    let mut shown: Vec<&str> = urls.lines().collect();
    shown.sort_unstable();
    let mut want: Vec<&str> = stack.links.iter().map(String::as_str).collect();
    want.sort_unstable();
    sheet.check(
        shown == want,
        "run 1: the Cards holds three cards, one for each link the search returned",
        &format!(
            "run 1: the Cards holds the links '{}', want {}",
            urls.replace('\n', " "),
            stack.links.join(" ")
        ),
    );
    sheet.check(
        holds(
            &cards,
            &[],
            r#".cards | length == 3 and all(.[]; (.title | length > 0) and (.url | startswith("https://")))"#,
        )?,
        "run 1: each card has a title and an https link",
        &format!(
            "run 1: the cards lack a title or an https link: {}",
            head(&cards, 400)
        ),
    );
    sheet.check(
        holds(
            components,
            &[],
            r#"[.[] | select(.component == "Mermaid")] | first | .code | startswith("graph TD")"#,
        )?,
        "run 1: the Mermaid is a graph TD",
        &format!(
            "run 1: the Mermaid is not a graph TD: {}",
            head(components, 400)
        ),
    );
    Ok(())
}

fn what_the_model_saw(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let requests = stack.requests()?;
    let offered = taken(
        &requests,
        &[
            "-r",
            r#"[.[0].body.tools // [] | .[].function.name] | join(" ")"#,
        ],
    )?;
    let offers = |tool: &str| offered.split(' ').any(|name| name == tool);
    for tool in ["search__web_search", "ui_catalog", "show"] {
        sheet.check(
            offers(tool),
            &format!("run 1: the model was offered {tool}"),
            &format!(
                "run 1: the model was not offered {tool} (tools: {})",
                or_none(&offered, "none")
            ),
        );
    }
    // One catalog tool: the thread-tools endpoint's get_ui_catalog is hidden from the model, which
    // has ui_catalog (adam-rs ADR 0006 status note). So the tool list no longer shows that the grant
    // reached the agent; its log does: adam warns when it holds a grant it cannot use.
    sheet.check(
        !offers("get_ui_catalog"),
        "run 1: the model was not offered get_ui_catalog (one catalog tool, ui_catalog)",
        &format!(
            "run 1: the model was offered get_ui_catalog beside ui_catalog (tools: {offered})"
        ),
    );
    if stack.docker.found() {
        let since = &stack.started;
        let out = stack
            .docker
            .app(&["logs", "--no-color", "--since", since, "researcher"])?;
        let log = [out.stdout, out.stderr].concat();
        let warned = String::from_utf8_lossy(&log).contains("the thread tools could not be listed");
        sheet.check(
            !warned,
            &format!(
                "run 1: the researcher listed the thread tools (no warning in its log since {since})"
            ),
            "run 1: the researcher could not list the thread tools: is MCP_ALLOW_INSECURE set on it, and thread-tools in ORCH_SURFACES?",
        );
    } else {
        sheet.say("skip run 1: docker is not available, so the researcher's log was not read for the thread-tools grant");
    }
    let search = tool_result(&requests, "cards-call-1")?;
    let first = stack.links.first().map_or("", String::as_str);
    sheet.check(
        search.contains(first),
        "run 1: the results of the search went back to the model",
        &format!(
            "run 1: the model got no search result for cards-call-1 ('{}')",
            head(&search, 200)
        ),
    );
    let catalog = tool_result(&requests, "cards-call-2")?;
    sheet.check(
        catalog.contains("Cards") && catalog.contains("Mermaid"),
        "run 1: ui_catalog told the model the screen has Cards and Mermaid",
        &format!(
            "run 1: the result of ui_catalog (cards-call-2) names no Cards and Mermaid: '{}'",
            head(&catalog, 300)
        ),
    );
    let show = tool_result(&requests, "cards-call-3")?;
    sheet.check(
        show.contains(SHOWN),
        "run 1: show was accepted (\"Shown to the person.\")",
        &format!(
            "run 1: the result of show (cards-call-3) is '{}', want \"Shown to the person.\"",
            head(&show, 300)
        ),
    );
    Ok(())
}

/// An older screen writes to the same thread.
fn run_2(stack: &Stack, sheet: &mut Sheet, thread: &str, catalog: &Catalog) -> Result<bool> {
    sheet.say("");
    sheet.say("run 2: the same thread from an older screen (it sends no catalog)");
    let text = "[mock:cards] and one more thing about it";
    let Some(run) = stack.stream(sheet, thread, "run 2", text, "{}")? else {
        return Ok(false);
    };
    sheet.check(
        ["success", "interrupt"].contains(&run.outcome.as_str()),
        &format!(
            "run 2: the run stream ended with RUN_FINISHED ({})",
            run.outcome
        ),
        &format!(
            "run 2: the run stream ended with '{}', want RUN_FINISHED",
            or_none(&run.outcome, "no terminal event")
        ),
    );
    if ["done", "blocked"].contains(&run.state.as_str()) {
        sheet.ok(&format!(
            "run 2: the thread ended {}, not failed",
            run.state
        ));
    } else {
        stack.not_done(sheet, "run 2", &run)?;
    }
    let missing: String = stack
        .links
        .iter()
        .filter(|url| !run.said.contains(*url))
        .map(|url| format!(" {url}"))
        .collect();
    sheet.check(
        missing.is_empty(),
        "run 2: the words name the three links",
        &format!("run 2: the words do not name{missing}"),
    );
    stack.one_catalog(
        sheet,
        thread,
        "run 2",
        "the thread's log still holds one ui_catalog event: the older screen added none",
    )?;
    let held = held(&run.events)?;
    sheet.check(
        held == catalog.name(),
        &format!(
            "run 2: the thread's catalog stays version {}",
            catalog.version
        ),
        &format!(
            "run 2: thread.uiCatalog is '{held}', want {}",
            catalog.name()
        ),
    );
    Ok(true)
}

/// A screen whose catalog has no Cards.
fn run_3(stack: &Stack, sheet: &mut Sheet, old: &Catalog) -> Result<bool> {
    let thread = uuid()?;
    sheet.say("");
    sheet.say(format!(
        "run 3: a new thread from a screen on catalog version {} (no Cards, no Mermaid)",
        old.version
    ));
    sheet.say(format!("thread {thread}"));
    let text = "[mock:cards] what is async rust?";
    let Some(run) = stack.stream(sheet, &thread, "run 3", text, &old.props()?)? else {
        return Ok(false);
    };
    stack.ended_done(sheet, "run 3", &run)?;
    stack.names_the_links(sheet, "run 3", &run.said);
    let surfaces = Surface::of(&run.events)?.count;
    sheet.check(
        surfaces == "0",
        "run 3: no a2ui-surface: the screen cannot draw cards, the answer is words",
        &format!("run 3: {surfaces} a2ui-surface activities for a screen without Cards, want none"),
    );
    let held = held(&run.events)?;
    sheet.check(
        held == old.name(),
        &format!(
            "run 3: the thread's state holds the older screen's catalog (version {})",
            old.version
        ),
        &format!("run 3: thread.uiCatalog is '{held}', want {}", old.name()),
    );
    let result = tool_result(&stack.requests()?, "cards-call-3")?;
    if result.is_empty() {
        sheet.bad("run 3: the model got no result for its show call (cards-call-3)");
    } else {
        sheet.check(
            !result.contains(SHOWN),
            "run 3: show was refused for a screen without Cards, and the researcher answered in words anyway",
            &format!("run 3: show was accepted for a screen whose catalog has no Cards: '{result}'"),
        );
    }
    Ok(true)
}

fn the_model(stack: &Stack, sheet: &mut Sheet) -> Result<()> {
    let requests = stack.requests()?;
    sheet.say("");
    let total = taken(&requests, &["-r", "length"])?;
    let errors = taken(
        &requests,
        &["-r", "[.[] | select(.status != 200)] | length"],
    )?;
    sheet.check(
        total.parse::<u64>().is_ok_and(|n| n >= 9) && errors == "0",
        &format!("the researcher's model answered all {total} requests of the three runs without an error"),
        &format!("the model mock got {total} mock-researcher requests, {errors} of them not answered 200 (want at least 9 and no error)"),
    );
    all_matched(sheet, "mock-model", &stack.model)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{answering, silent};
    use super::*;
    use crate::util::root;

    fn scenario(base: &str, sheet: &mut Sheet) -> Result<i32> {
        let env = Env::of(&[
            ("BASE_URL", base),
            ("MOCK_MODEL_URL", base),
            ("MOCK_MCP_SEARCH_URL", base),
            ("RESEARCHER_URL", base),
            ("AUTH_BEARER", "t"),
            ("TIMEOUT", "1"),
            ("RPC_TIMEOUT", "1"),
        ]);
        run_with(&env, &root(), sheet, &Docker::of(vec!["true".into()]))
    }

    #[test]
    fn a_failed_assertion_exits_non_zero() -> Result<()> {
        let base = answering(|_, path| {
            let body = if path.ends_with("listAgents") {
                r#"[{"id":"researcher"}]"#
            } else if path.ends_with("runAgent") {
                r#"[{"kind":"event","event":{"type":"RUN_FINISHED"}}]"#
            } else {
                r#"{"state":"failed"}"#
            };
            (200, body.to_string())
        })?;
        let mut sheet = Sheet::new();
        assert_eq!(scenario(&base, &mut sheet)?, 1);
        for line in [
            "ok   the lock matches the catalog",
            "FAIL run 1: the thread ended 'failed'",
            "ok   run 1: the researcher listed the thread tools",
            "FAIL run 3: the model got no result for its show call",
            "cards e2e FAILED",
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
}
