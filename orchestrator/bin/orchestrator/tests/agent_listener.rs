//! The agents' listener (`server.agentListener`, ADR 0122): with the edge's stamp read on the API
//! listener, the thread tools move to a port of their own, and the API listener no longer serves
//! them. `auth.edge.trustedPeers` is gone: a file that has it does not start. The database tests need
//! `ORCH_TEST_DATABASE_URL` (they skip without); the configuration tests always run.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

/// The per-test schema helper of the Postgres store's own tests, shared instead of copied.
#[path = "../../../crates/store-postgres/tests/support/mod.rs"]
mod pgdb;

/// The addresses the binary binds, read from its log (see the module).
mod support;
use support::{agents_bound, bound};

const BIN: &str = env!("CARGO_BIN_EXE_orchestrator");
const THREAD_TOOLS_SECRET: &str = "thread-tools-secret-0123456789abcdef0123456789abcdef";
const AGENT_TOKEN: &str = "agent-token-0123456789abcdef";
const THREAD: &str = "0190aaaa-0000-7000-8000-000000000123";
const PERSON: &str = "4f2a9c1e-0b7d-4c55-9e1a-6d3f8a2b7c10";

/// A scratch directory removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let dir =
            std::env::temp_dir().join(format!("orch-agents-{}", uuid::Uuid::now_v7().simple()));
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.file(name);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A running binary, killed on drop so a failed assertion never leaves a process behind.
struct Running {
    child: Child,
    log: PathBuf,
}

impl Running {
    fn log(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }

    fn exited(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().unwrap()
    }

    fn wait(&mut self, within: Duration) -> ExitStatus {
        let deadline = Instant::now() + within;
        loop {
            if let Some(status) = self.exited() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "the process did not exit within {within:?}; log:\n{}",
                self.log()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl support::Process for Running {
    fn log(&self) -> String {
        Running::log(self)
    }

    fn exited(&mut self) -> Option<ExitStatus> {
        Running::exited(self)
    }
}

/// A configuration file in the edge mode with the thread tools mounted, `server` extra keys and
/// `auth` extra keys as given. Every listener is on port 0 (the operating system picks).
fn config(scratch: &Scratch, server: &str, auth: &str) -> PathBuf {
    let agents = scratch.write(
        "agents.yaml",
        "- id: fake\n  name: Fake agent\n  cardUrl: http://127.0.0.1:9/card\n  wire: a2a\n  tokenEnv: AGENT_TOKEN\n",
    );
    scratch.write(
        "config.yaml",
        &format!(
            "\
version: 1
server:
  listen: 127.0.0.1:0
  surfaces: [agui, thread-tools]
{server}
database: {{ url: {{ env: DATABASE_URL }} }}
agents: {{ file: {} }}
threadTools:
  url: http://127.0.0.1:8082
  secret: {{ env: THREAD_TOOLS_SECRET }}
auth:
  mode: edge
{auth}
",
            agents.display()
        ),
    )
}

/// Starts the binary with exactly `env` (no inherited variables: no proxy, no stray configuration).
fn spawn(scratch: &Scratch, config: &Path, env: &[(&str, &str)]) -> Running {
    let log = scratch.file("out.log");
    let out = fs::File::create(&log).unwrap();
    let child = Command::new(BIN)
        .args(["--config", config.to_str().unwrap()])
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .spawn()
        .unwrap();
    Running { child, log }
}

fn env(database_url: &str) -> Vec<(&str, &str)> {
    vec![
        ("DATABASE_URL", database_url),
        ("THREAD_TOOLS_SECRET", THREAD_TOOLS_SECRET),
        ("AGENT_TOKEN", AGENT_TOKEN),
        ("NO_PROXY", "127.0.0.1,localhost"),
    ]
}

/// A configuration the rules refuse stops the process before it connects to anything: exit 78,
/// with the key in the log.
fn refused(server: &str, auth: &str, key_and_reason: &str) {
    let scratch = Scratch::new();
    let config = config(&scratch, server, auth);
    let mut run = spawn(
        &scratch,
        &config,
        &env("postgres://u:pw@127.0.0.1:9/never-reached"),
    );
    let status = run.wait(Duration::from_secs(30));
    assert_eq!(status.code(), Some(78), "EX_CONFIG; {}", run.log());
    assert!(
        run.log().contains(key_and_reason),
        "wanted {key_and_reason:?} in the log:\n{}",
        run.log()
    );
}

#[test]
fn an_edge_mode_with_the_thread_tools_needs_the_agents_listener() {
    refused(
        "",
        "",
        "server.agentListener: required when auth.mode is edge and server.surfaces mounts thread-tools",
    );
}

#[test]
fn the_trusted_peers_of_before_stop_the_process() {
    refused(
        "  agentListener: { listen: 127.0.0.1:0 }",
        "  edge: { trustedPeers: [10.42.0.0/16] }",
        "auth.edge: unknown key",
    );
}

#[test]
fn a_bad_key_of_the_signature_check_stops_the_process_naming_it() {
    // The URL's variable is unset too: the secrets pass names both, and the process opens no connection.
    refused(
        "  agentListener:\n    listen: 127.0.0.1:0\n    verify:\n      redis: { url: { env: VERIFY_REDIS_URL } }\n      idpKeys: [short]\n      audience: https://orchestrator.example:8082",
        "",
        "server.agentListener.verify.idpKeys[0]",
    );
}

/// A started binary: its API address, its agents' address and the client.
struct Started {
    _run: RefCell<Running>,
    main: String,
    agents: String,
    client: orch_rpc::testing::Client,
    _scratch: Scratch,
}

async fn start(db: &pgdb::TestDb) -> Started {
    let scratch = Scratch::new();
    let config = config(&scratch, "  agentListener: { listen: 127.0.0.1:0 }", "");
    let database_url = db.pinned_url();
    let direct = pgdb::direct_counterpart(&database_url);
    let mut env = env(&database_url);
    if let Some(direct) = &direct {
        env.push(("DATABASE_DIRECT_URL", direct.as_str()));
    }
    let run = RefCell::new(spawn(&scratch, &config, &env));
    let client = orch_rpc::testing::Client::new();
    let main = format!("http://{}", bound(&run).await);
    let agents = format!("http://{}", agents_bound(&run).await);
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        if let Ok(response) = client.get(format!("{main}/healthz")).send().await
            && response.status().as_u16() == 200
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the binary did not answer /healthz; log:\n{}",
            run.borrow().log()
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Started {
        _run: run,
        main,
        agents,
        client,
        _scratch: scratch,
    }
}

fn stamped(req: orch_rpc::testing::RequestBuilder) -> orch_rpc::testing::RequestBuilder {
    req.header("x-edge-verified", "1")
        .header("x-edge-sub", PERSON)
        .header("x-account-id", PERSON)
        .header("x-edge-kind", "phone")
}

#[tokio::test]
async fn the_thread_tools_are_on_the_agents_listener_and_nowhere_else() {
    let Some(db) = pgdb::TestDb::new().await else {
        eprintln!("skipping: ORCH_TEST_DATABASE_URL is not set");
        return;
    };
    let started = start(&db).await;
    let tools = format!("/thread-tools/{THREAD}/mcp");

    // the API listener takes the stamp as the person, and no longer serves the thread tools
    let me = stamped(started.client.get(format!("{}/api/me", started.main)))
        .send()
        .await
        .unwrap();
    assert_eq!(me.status().as_u16(), 200);
    let gone = stamped(started.client.post(format!("{}{tools}", started.main)))
        .send()
        .await
        .unwrap();
    assert_eq!(gone.status().as_u16(), 404, "the thread tools left the API");

    // the agents' listener: the thread tools' own guard answers (no token: 401 with a Bearer
    // challenge), and a stamp there is no one
    let tool = stamped(started.client.post(format!("{}{tools}", started.agents)))
        .send()
        .await
        .unwrap();
    assert_eq!(tool.status().as_u16(), 401);
    assert!(
        tool.headers()["www-authenticate"]
            .to_str()
            .unwrap()
            .starts_with("Bearer"),
        "the thread token's challenge, not the identity layer's"
    );
    for path in ["/api/me", "/api/agents", "/agui/agents/fake", "/healthz"] {
        let r = stamped(started.client.get(format!("{}{path}", started.agents)))
            .send()
            .await
            .unwrap();
        assert_eq!(
            r.status().as_u16(),
            404,
            "{path} is not on the agents' listener"
        );
    }
}
