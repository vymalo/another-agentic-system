//! Kills an embedded application in the middle of a run and shows that it resumes: the thread from
//! its log and the agent's run from adam's engine on its SQLite journal, to its answer, with no step
//! in the log twice (ADR 0076 decision 5).
//!
//! The example runs itself three times. The parent starts a child that opens the application (the
//! orchestrator on `orch.sqlite`, adam's engine on `agent.sqlite`, the `orch-agent-adam` adapter
//! between them) and creates a thread whose run calls the application's `step` tool five times, 300 ms
//! a call. It kills the child with SIGKILL once the log holds the second step, and starts a second
//! child on the same two files, which waits for the thread to finish and checks the log: the run's
//! answer is in it, and the steps it holds are in order, once each, the first two among them. The
//! dispatcher's job lease is 30 s, so the resume takes about 30 s.
//!
//! The engine resumes the run as soon as it starts, and the run usually ends before the dispatcher
//! re-attaches to it: the dispatcher then reads the ended run, whose answer is durable. The steps the
//! run took meanwhile were live events that no stream followed, so the log does not hold them; the
//! engine offers no history of a run's steps to read them back from.
//!
//! The model is scripted and stateless: it asks for the next step until the history holds five
//! results, then answers. A resumed run asks it only for what is left.
//!
//! ```sh
//! cargo run -p orch-embed --example kill_resume
//! KILL_RESUME_DISABLED=1 cargo run -p orch-embed --example kill_resume   # fails: nothing resumes
//! ```

use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use futures::stream::BoxStream;
use orch_agent_adam::adam_engine::adam_agent_fs::{Dir, Strictness};
use orch_agent_adam::adam_engine::adam_assembly::AgentDef;
use orch_agent_adam::adam_engine::adam_core::{DynStore, TurnKeys};
use orch_agent_adam::adam_engine::adam_model::{
    DynModel, Message, MockModel, ModelClient, ModelDelta, ModelError, ModelRequest, ModelResponse,
    ToolCall,
};
use orch_agent_adam::adam_engine::{Engine, Limits};
use orch_agent_adam::adam_store_sqlite::SqliteStore;
use orch_agent_adam::{
    EngineAgentClient, HostToolCall, HostToolOutcome, HostToolSpec, HostTools, host_tools,
};
use orch_app::{AgentDirectory, AgentEntry};
use orch_core::{AgentId, EventBody, StepPhase, StepState, ThreadId, ThreadState, UserId};
use orch_embed::Embedded;
use serde_json::json;
use tokio::io::{AsyncBufReadExt as _, BufReader};
use tokio::process::Command;

const STEPS: usize = 5;
const KILL_AFTER: usize = 2;
type Failure = Box<dyn std::error::Error>;

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("first") => first(&args[2]).await,
        Some("resume") => resume(&args[2], args[3].parse()?).await,
        _ => parent().await,
    }
}

/// The scripted model: the next `step` while the history holds fewer than [`STEPS`] results, then
/// the answer. It reads only the request, so a process that resumes the run needs no script.
struct Stepper;

#[async_trait]
impl ModelClient for Stepper {
    async fn complete(&self, req: ModelRequest) -> Result<ModelResponse, ModelError> {
        Self::turn(&req).complete(req).await
    }

    async fn stream(
        &self,
        req: ModelRequest,
    ) -> Result<BoxStream<'static, Result<ModelDelta, ModelError>>, ModelError> {
        Self::turn(&req).stream(req).await
    }
}

impl Stepper {
    fn turn(req: &ModelRequest) -> MockModel {
        let done = req
            .messages
            .iter()
            .filter(|message| matches!(message, Message::Tool { .. }))
            .count();
        let turn = MockModel::new();
        if done < STEPS {
            let n = done + 1;
            turn.push_tool_calls(vec![ToolCall::new(
                format!("call-{n}"),
                "step",
                json!({ "n": n }),
            )]);
        } else {
            turn.push_text(format!("done after {STEPS} steps"));
        }
        turn
    }
}

/// The application's `step` tool: it takes 300 ms.
struct Steps;

#[async_trait]
impl HostTools for Steps {
    async fn call(&self, call: HostToolCall) -> HostToolOutcome {
        tokio::time::sleep(Duration::from_millis(300)).await;
        HostToolOutcome::Text(format!("{} done", call.call_id))
    }
}

/// The agent's folder, written into `dir`.
fn agent(dir: &Path) -> Result<AgentDef, Failure> {
    let folder = dir.join("folder");
    std::fs::create_dir_all(folder.join("agent"))?;
    std::fs::write(
        folder.join("agent/instructions.md"),
        "---\nname: steps\ndescription: Takes its steps.\n---\nCall step until you are told to stop.\n",
    )?;
    Ok(AgentDef::from_source(&Dir::new(&folder), Strictness::Lenient)?.remove(0))
}

/// An application on the two files of `dir`: the thread log and the engine's journal. With `steps`
/// false the engine is not started, so nothing steps the run.
async fn open(dir: &str, steps: bool) -> Result<Embedded<EngineAgentClient>, Failure> {
    let dir = Path::new(dir);
    let store: DynStore = Arc::new(SqliteStore::open(dir.join("agent.sqlite"))?);
    let model: DynModel = Arc::new(Stepper);
    let mut limits = Limits::default();
    limits.lease_ttl = Duration::from_secs(2);
    let tools = host_tools(
        [HostToolSpec {
            name: "step".to_owned(),
            description: "Takes the next step.".to_owned(),
            parameters: json!({"type": "object", "properties": {"n": {"type": "integer"}}}),
        }],
        Arc::new(Steps),
    );
    let engine = Engine::builder(store, agent(dir)?, model, "m")
        .limits(limits)
        .turn_keys(<dyn TurnKeys>::ephemeral()?)
        .tools(tools)
        .start()
        .await?;
    if !steps {
        engine.shutdown().await?;
    }
    let client = EngineAgentClient::new(engine, "adam");
    let directory = AgentDirectory::new(vec![AgentEntry {
        endpoint: client.endpoint(AgentId::new("steps")),
        name: "Steps".to_owned(),
    }]);
    Ok(Embedded::open(
        dir.join("orch.sqlite"),
        UserId::new("local@example.invalid"),
        directory,
        client,
    )
    .await?)
}

/// The number of each `step` call whose end the log holds, in the order the log holds them.
async fn steps_done(
    embed: &Embedded<EngineAgentClient>,
    thread: ThreadId,
) -> Result<Vec<usize>, Failure> {
    Ok(embed
        .events(thread)
        .await?
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::AgentStep(step)
                if step.phase == StepPhase::End && step.state == StepState::Completed =>
            {
                step.id.rsplit_once("tool:call-")?.1.parse().ok()
            }
            _ => None,
        })
        .collect())
}

/// The first process: starts the thread and reports each step as it is logged, until it is killed.
async fn first(dir: &str) -> Result<(), Failure> {
    let embed = open(dir, true).await?;
    let thread = embed
        .create_thread(&AgentId::new("steps"), "take your steps")
        .await?;
    println!("THREAD {}", thread.id);
    let mut reported = 0;
    loop {
        let done = steps_done(&embed, thread.id).await?;
        for n in &done[reported..] {
            println!("STEP {n}");
        }
        reported = done.len();
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// The second process: resumes, and checks the log.
async fn resume(dir: &str, thread: ThreadId) -> Result<(), Failure> {
    // With resume disabled the engine is shut down at once and steps nothing: the check must fail.
    let disabled = std::env::var_os("KILL_RESUME_DISABLED").is_some();
    let embed = open(dir, !disabled).await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(75);
    loop {
        if embed.read_thread(thread).await?.state == ThreadState::Done {
            break;
        }
        if tokio::time::Instant::now() > deadline {
            return Err("the thread did not finish after the restart".into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let done = steps_done(&embed, thread).await?;
    let in_order = done.iter().enumerate().all(|(at, n)| *n == at + 1);
    if !in_order || done.len() < KILL_AFTER || done.len() > STEPS {
        return Err(format!(
            "steps 1, 2, ... in order, once each, the first {KILL_AFTER} among them: the log holds {done:?}"
        )
        .into());
    }
    let answer = format!("done after {STEPS} steps");
    let answered = embed
        .events(thread)
        .await?
        .iter()
        .any(|event| format!("{:?}", event.body).contains(&answer));
    if !answered {
        return Err("the run's answer is not in the log".into());
    }
    println!("resumed: the answer is in the log, steps {done:?} once each, thread done");
    embed.shutdown().await;
    Ok(())
}

async fn parent() -> Result<(), Failure> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let dir = std::env::temp_dir().join(format!("orch-kill-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    let dir_name = dir.to_string_lossy().into_owned();
    let exe = std::env::current_exe()?;

    let mut child = Command::new(&exe)
        .args(["first", &dir_name])
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let mut lines = BufReader::new(child.stdout.take().ok_or("no stdout")?).lines();
    let mut thread = None;
    let mut killed_after = Vec::new();
    let reading = async {
        while let Some(line) = lines.next_line().await? {
            if let Some(id) = line.strip_prefix("THREAD ") {
                thread = Some(id.to_owned());
            } else if let Some(step) = line.strip_prefix("STEP ") {
                let step: usize = step.parse()?;
                killed_after.push(step);
                if step == KILL_AFTER {
                    return Ok::<_, Failure>(());
                }
            }
        }
        Err("the first process ended before its second step".into())
    };
    tokio::time::timeout(Duration::from_secs(30), reading)
        .await
        .map_err(|_| "the first process did not reach its second step")??;
    child.kill().await?; // SIGKILL: no lease released, no shutdown
    println!("killed after steps {killed_after:?}");
    assert!(killed_after.len() < STEPS, "killed mid-run");
    let thread = thread.ok_or("the first process did not name its thread")?;

    let status = Command::new(&exe)
        .args(["resume", &dir_name, &thread])
        .status()
        .await?;
    let _ = std::fs::remove_dir_all(&dir);
    if !status.success() {
        return Err("the second process did not resume the run".into());
    }
    println!("ok");
    Ok(())
}
