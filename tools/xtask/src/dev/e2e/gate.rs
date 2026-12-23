//! What the two scenarios of the gate share: a run on a new thread, its events, the thread of the
//! resource API, and a run the gate refuses.

use std::time::Duration;

use anyhow::Result;

use super::rpc::{Arg, Reply, Rpc, auth_header, error_message, events_of, frames_code};
use super::wait::{self, Limit};
use super::{Env, Sheet, Stop, head, jq, jqr, uuid};

/// How often a thread's state is asked for, and how many times: as in the scripts.
const POLL: Duration = Duration::from_millis(200);
const POLLS: u64 = 100;

pub(super) struct Gate {
    pub rpc: Rpc,
    pub agent: String,
    /// `TIMEOUT`: the seconds a run may take.
    pub timeout: u64,
    /// The thread of the last run.
    pub thread: String,
    /// The events of the last run, as an array.
    events: String,
}

impl Gate {
    pub fn new(env: &Env, agent: &str) -> Result<Self> {
        let base = env.or("BASE_URL", "http://127.0.0.1:8080");
        let auth = auth_header(env, &env.or("AUTH_EMAIL", "dev@example.com"))?;
        Ok(Self {
            rpc: Rpc::new(env, &base, auth)?,
            agent: env.or("AGENT_ID", agent),
            timeout: env.seconds("TIMEOUT", 90)?,
            thread: String::new(),
            events: "[]".into(),
        })
    }

    /// A RunAgentInput, with the gate request in forwardedProps when given.
    fn input(&self, thread: &str, text: &str, asked: &str) -> Result<String> {
        let (run, message) = (uuid()?, uuid()?);
        Ok(jq(
            &[
                "-n",
                "--arg",
                "thread",
                thread,
                "--arg",
                "run",
                &run,
                "--arg",
                "msg",
                &message,
                "--arg",
                "text",
                text,
                "--arg",
                "gate",
                asked,
                r#"{
    threadId: $thread, runId: $run, state: {}, tools: [], context: [],
    messages: [{id: $msg, role: "user", content: $text}],
    forwardedProps: (if $gate == "" then {} else {"vymalo.gate": ($gate | fromjson)} end)
  }"#,
            ],
            "",
        )?
        .1)
    }

    /// `runAgent` on `thread`: what `rpc_frames_code` printed, and the answer.
    fn post(&self, thread: &str, text: &str, asked: &str) -> Result<(String, String)> {
        let input = self.input(thread, text, asked)?;
        let reply = self.rpc.frames(
            "runAgent",
            &[Arg::Text("agentId", &self.agent), Arg::Json("body", &input)],
            Some(self.timeout),
        )?;
        Ok((frames_code(&reply), reply.body))
    }

    /// Starts a run on a new thread and waits for its response to end.
    pub fn run(&mut self, sheet: &mut Sheet, text: &str, asked: &str) -> Result<()> {
        self.thread = uuid()?;
        let (code, frames) = self.post(&self.thread, text, asked)?;
        if code != "200" {
            sheet.bad(&format!(
                "runAgent {} answered HTTP {code}: {}",
                self.agent,
                head(&frames, 400)
            ));
            return Err(Stop(1).into());
        }
        self.events = jq(&["-s", "."], &events_of(&frames)?)?.1;
        Ok(())
    }

    /// A jq expression over the events of the last run, as raw text.
    pub fn ev(&self, program: &str) -> Result<String> {
        jqr(program, &self.events)
    }

    /// Waits until the resource API's view catches up with the stream.
    pub fn wait_state(&self, sheet: &mut Sheet, thread: &str, state: &str) -> Result<()> {
        let limit = Limit::Looks {
            looks: POLLS,
            silent_after: Duration::from_secs(self.timeout),
        };
        let (reached, _) = wait::for_thread(&self.rpc, thread, POLL, limit, |reply| {
            if !reply.ok() {
                eprintln!("{}", reply.error);
            }
            Ok(jqr(".state", &reply.body)? == state)
        })?;
        if !reached {
            sheet.bad(&format!("thread {thread} never reached {state}"));
        }
        Ok(())
    }

    /// `rpc getThread`, its error on stderr.
    fn get_thread(&self, thread: &str) -> Result<Reply> {
        let reply = self
            .rpc
            .call("getThread", &[Arg::Text("threadId", thread)])?;
        if !reply.ok() {
            eprintln!("{}", reply.error);
        }
        Ok(reply)
    }

    /// `jq -r` over the thread of the resource API.
    pub fn thread_of(&self, thread: &str, program: &str) -> Result<String> {
        jqr(program, &self.get_thread(thread)?.body)
    }

    /// `jq -r` over the export of the thread.
    pub fn export_of(&self, thread: &str, program: &str) -> Result<String> {
        let reply = self.rpc.export(thread)?;
        if !reply.ok() {
            eprintln!("{}", reply.error);
        }
        jqr(program, &reply.body)
    }

    /// A run the gate refuses before its stream opens: the message says why, and there is no thread.
    pub fn refused(
        &self,
        sheet: &mut Sheet,
        what: &str,
        text: &str,
        asked: &str,
        detail: &str,
    ) -> Result<()> {
        let thread = uuid()?;
        let (code, frames) = self.post(&thread, text, asked)?;
        sheet.expect(&format!("{what}: refused"), &code, "refused");
        let message = error_message(&frames)?;
        let (ok, said) = jq(&["-Rr", "--arg", "f", detail, "contains($f)"], &message)?;
        sheet.expect(
            &format!("{what}: the message says why"),
            if ok { &said } else { "unreadable" },
            "true",
        );
        sheet.expect(
            &format!("{what}: no thread was created"),
            &self
                .rpc
                .status("getThread", &[Arg::Text("threadId", &thread)])?,
            "404",
        );
        Ok(())
    }
}
