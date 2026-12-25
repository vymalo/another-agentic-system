//! What an agent does with a person's memory (ADR 0091, slice M2, `docs/api/memory-v1.md`): the thread's switch, and
//! the three calls behind `memory_read`, `memory_save` and `memory_forget`.
//!
//! | Call | Who | What |
//! |---|---|---|
//! | [`set_thread_memory`](App::set_thread_memory) | the thread's owner | turns the switch of one thread on or off |
//! | [`agent_memory`](App::agent_memory) | the thread-tools endpoint | what an agent may do in a thread **now** |
//! | [`note_call`](App::note_call) | the thread-tools endpoint | reads, saves or forgets, when that allows it |
//!
//! # Both must allow it, on every call
//!
//! The grant of the person for this agent, and the switch of the thread. Both are read again for every call, so
//! turning either off stops the next one. The rules are `orch_core`'s ([`check_call`]).
//!
//! # A switch that is on counts as off
//!
//! - in a **temporary** thread: nothing of it is kept (ADR 0114), and a note is kept for good;
//! - in a thread where **somebody else has written** (a GitHub delivery, another person's agent): their words could make the agent read the
//!   person's notes back to them, or save a note of their own ([`App::is_the_owners_alone`]).
//!
//! # A new thread starts with the switch on
//!
//! When the person let its agent read or write their notes (amended 2026-12-25). A thread that exists keeps its switch.
//! A thread an API key makes starts with it off, and a key does not turn it on.
//! A person whose settings cannot be read gets a thread with the switch off: it never fails a new thread.
//!
//! # The log
//!
//! `memory_switched` says the switch, `memory_noted` says which note an agent wrote or forgot: an id, **never its words**.
//! The words are in the call's own step only, which no fork, export or shared reader gets.

use orch_core::{
    Actor, AgentId, ForgetInput, Grant, Input, MemoryError, MemoryNotedData, MemoryTool, Note,
    NoteChange, ReadInput, ReadResult, Refusal, SaveInput, Snapshot, ThreadId, ThreadRecord,
    ThreadSwitch, UserId, check_call, listed, report, transition,
};
use orch_ports::{Clock as _, IdGen as _, MemoryNoteStoreError, Ports};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use super::memory::{ID_ATTEMPTS, note_id, plausible, store_error};
use super::{App, ApplyOutcome};
use crate::{AppError, MemoryRefusal, Permission, Requester};

/// What one agent may do with the notes of a thread's owner, in that thread, as of the moment it was read.
#[derive(Debug, Clone)]
pub struct AgentMemory {
    owner: UserId,
    thread: ThreadId,
    job: u32,
    agent: AgentId,
    switch: ThreadSwitch,
    main_caller: bool,
    grant: Option<Grant>,
}

impl AgentMemory {
    /// Whether `tools/list` offers `tool`.
    pub fn lists(&self, tool: MemoryTool) -> bool {
        listed(tool, self.switch, self.main_caller, self.grant)
    }

    /// Whether a call of `tool` may run.
    ///
    /// # Errors
    /// The [`Refusal`] the contract gives.
    pub fn check(&self, tool: MemoryTool) -> Result<(), Refusal> {
        check_call(tool, self.switch, self.main_caller, self.grant)
    }
}

/// A call of a memory tool, its input checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteCall {
    /// `memory_read`.
    Read(ReadInput),
    /// `memory_save`.
    Save(SaveInput),
    /// `memory_forget`.
    Forget(ForgetInput),
}

impl NoteCall {
    /// The call of `tool` with `input`.
    ///
    /// # Errors
    /// [`MemoryError::Invalid`] or [`MemoryError::TooLong`] for an input that is not one.
    pub fn parse(tool: MemoryTool, input: &Value) -> Result<Self, MemoryError> {
        Ok(match tool {
            MemoryTool::Read => NoteCall::Read(ReadInput::parse(input)?),
            MemoryTool::Save => NoteCall::Save(SaveInput::parse(input)?),
            MemoryTool::Forget => NoteCall::Forget(ForgetInput::parse(input)?),
        })
    }

    /// The tool of the call.
    pub fn tool(&self) -> MemoryTool {
        match self {
            NoteCall::Read(_) => MemoryTool::Read,
            NoteCall::Save(_) => MemoryTool::Save,
            NoteCall::Forget(_) => MemoryTool::Forget,
        }
    }
}

/// What a memory call answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteAnswer {
    /// The notes of a read.
    Read(ReadResult),
    /// The note a save stored.
    Saved(Note),
    /// Whether a forget found the note.
    Forgotten(bool),
}

/// Why a memory call did not run.
#[derive(Debug, thiserror::Error)]
pub enum NoteFailure {
    /// The contract refuses it.
    #[error("the memory call is refused")]
    Refused(Refusal),
    /// The store or the log failed.
    #[error(transparent)]
    Failed(#[from] AppError),
}

/// The id of the note a call saves: the same for a repeat of the call, so that an agent that lost the answer and asks
/// again does not save the note twice.
fn id_of_call(memory: &AgentMemory, call: &str) -> String {
    let digest = Sha256::digest(
        format!(
            "{}\n{}\n{}\n{call}",
            memory.thread, memory.agent, memory.job
        )
        .as_bytes(),
    );
    let hex: String = digest.iter().take(6).map(|b| format!("{b:02x}")).collect();
    format!("m-{hex}")
}

impl<P: Ports> App<P> {
    /// Turns the memory switch of one of the person's own threads on or off, in any state of the thread, and answers
    /// the thread. The same value changes nothing. It is read by the agent's next call.
    ///
    /// Turning it **off** always works. Turning it on is refused for a temporary thread, a helper's thread and a
    /// thread a delivery started: no agent of theirs may use the person's notes, whatever the switch says. It is
    /// refused to an API key too: a key that could ask an agent for the notes would read them without a scope for it.
    ///
    /// # Errors
    /// [`MemoryRefusal::Disabled`] for a deployment with no memory, [`AppError::NotFound`] for a thread that is not
    /// the person's, [`AppError::Forbidden`] without `thread.write`, [`AppError::Unprocessable`] for a thread that
    /// cannot have it.
    pub async fn set_thread_memory(
        &self,
        who: &impl Requester,
        id: ThreadId,
        on: bool,
    ) -> Result<ThreadRecord, AppError> {
        self.memory_store()?;
        let access = self.access(who);
        if on && who.key_id().is_some() {
            return Err(AppError::Forbidden {
                permission: Permission::ThreadWrite,
                detail: "an API key does not turn memory on; the person does, signed in".to_owned(),
            });
        }
        let record = self.writable_thread(&access, id).await?;
        if record.owner != *who.user() {
            return Err(AppError::NotFound);
        }
        if on && let Some(why) = never_has_memory(&record) {
            return Err(AppError::Unprocessable(why.to_owned()));
        }
        if record.job.memory == on {
            return Ok(record);
        }
        let input = Input::SetMemory {
            actor: Actor::user(who.user()),
            on,
        };
        match self.apply(id, input, None, None, None).await? {
            ApplyOutcome::Applied { thread, .. } => Ok(thread),
            ApplyOutcome::Duplicate => Err(AppError::internal(
                "a memory switch without an idempotency key was reported as a duplicate",
            )),
            ApplyOutcome::Fenced => Err(AppError::internal(
                "a commit without a lease was reported as fenced",
            )),
        }
    }

    /// What `agent` may do with the notes of the owner of `thread`, read now. `main_caller` is whether the call comes
    /// from the agent the thread is addressed to, not from one it asked; a helper's thread has none.
    ///
    /// For the thread-tools endpoint, whose token authorised the call: there is no ownership check.
    ///
    /// # Errors
    /// [`AppError::Memory`] for a deployment with no memory or a store that fails, and the thread store's failures.
    pub async fn agent_memory(
        &self,
        thread: &ThreadRecord,
        agent: &AgentId,
        main_caller: bool,
    ) -> Result<AgentMemory, AppError> {
        let store = self.memory_store()?;
        let on = thread.job.memory
            && never_has_memory(thread).is_none()
            && self.is_the_owners_alone(thread, agent).await?;
        let grant = store
            .memory_settings(&thread.owner)
            .await
            .map_err(store_error)?
            .grant(agent.as_str());
        Ok(AgentMemory {
            owner: thread.owner.clone(),
            thread: thread.id,
            job: thread.job.number,
            agent: agent.clone(),
            switch: if on {
                ThreadSwitch::On
            } else {
                ThreadSwitch::Off
            },
            main_caller: main_caller && thread.child_of.is_none(),
            grant,
        })
    }

    /// Runs `call` as `memory` allows it. `call_id` is the agent's own id of the call, when it gave one: a save with
    /// the same id and the same words answers the note the first one stored.
    ///
    /// # Errors
    /// [`NoteFailure::Refused`] with the contract's refusal, [`NoteFailure::Failed`] for a store that fails.
    pub async fn note_call(
        &self,
        memory: &AgentMemory,
        call: &NoteCall,
        call_id: Option<&str>,
    ) -> Result<NoteAnswer, NoteFailure> {
        memory.check(call.tool()).map_err(NoteFailure::Refused)?;
        let store = self.memory_store()?;
        match call {
            NoteCall::Read(input) => Ok(NoteAnswer::Read(
                store
                    .read_notes(&memory.owner, input)
                    .await
                    .map_err(store_error)?,
            )),
            NoteCall::Save(text) => {
                let note = self.save_agent_note(memory, text, call_id).await?;
                self.say_note(memory, &note.id, NoteChange::Saved).await;
                Ok(NoteAnswer::Saved(note))
            }
            NoteCall::Forget(id) => {
                let gone = plausible(&id.0)
                    && store
                        .forget_note(&memory.owner, id)
                        .await
                        .map_err(store_error)?;
                if gone {
                    self.say_note(memory, &id.0, NoteChange::Forgotten).await;
                }
                Ok(NoteAnswer::Forgotten(gone))
            }
        }
    }

    async fn save_agent_note(
        &self,
        memory: &AgentMemory,
        text: &SaveInput,
        call_id: Option<&str>,
    ) -> Result<Note, NoteFailure> {
        let store = self.memory_store()?;
        let mut id = call_id.map(|call| id_of_call(memory, call));
        for _ in 0..ID_ATTEMPTS {
            let this = id
                .take()
                .unwrap_or_else(|| note_id(self.ports().ids().new_id()));
            let at = self.ports().clock().now();
            let saved = store
                .save_note(
                    &memory.owner,
                    text,
                    memory.agent.as_str(),
                    Some(memory.thread),
                    &this,
                    at,
                )
                .await;
            match saved {
                Ok(note) => return Ok(note),
                Err(MemoryNoteStoreError::Exists) => {
                    // the call was made before: its note is the answer, unless the words are others
                    let held = store
                        .list_notes(&memory.owner)
                        .await
                        .map_err(store_error)?
                        .into_iter()
                        .find(|note| note.id == this);
                    if let Some(note) = held
                        && note.text == text.0
                        && note.conversation == Some(memory.thread)
                    {
                        return Ok(note);
                    }
                }
                Err(MemoryNoteStoreError::TooMany { .. }) => {
                    return Err(NoteFailure::Refused(Refusal::Refused(MemoryError::TooMany)));
                }
                Err(e) => return Err(store_error(e).into()),
            }
        }
        Err(AppError::internal("a note id was held four times in a row").into())
    }

    /// Says in the log which note an agent wrote or forgot. The note is written already, and the call's step says it
    /// too, so a failure here is logged and the call answers.
    async fn say_note(&self, memory: &AgentMemory, note: &str, change: NoteChange) {
        let input = Input::MemoryNoted {
            actor: Actor::agent(&memory.agent, None),
            data: MemoryNotedData {
                note: note.to_owned(),
                change,
            },
        };
        let key = format!("memory:{}:{note}", change.as_str());
        match self
            .apply(memory.thread, input, Some(key), None, None)
            .await
        {
            Ok(ApplyOutcome::Applied { .. } | ApplyOutcome::Duplicate) => {}
            Ok(ApplyOutcome::Fenced) => {
                tracing::warn!(thread = %memory.thread, "a note changed and the log did not say so");
            }
            Err(error) => {
                tracing::warn!(thread = %memory.thread, error = %report(&error), "a note changed and the log did not say so");
            }
        }
    }

    /// Whether a new thread of `owner` with `agent` starts with the switch on: the person let that agent read or write
    /// their notes. Off for a thread an API key makes, as [`set_thread_memory`](Self::set_thread_memory) says. Off, and
    /// logged, when the settings cannot be read: a new thread never waits for them.
    pub(super) async fn starts_with_memory(&self, who: &impl Requester, agent: &AgentId) -> bool {
        if who.key_id().is_some() {
            return false;
        }
        let Ok(store) = self.memory_store() else {
            return false;
        };
        match store.memory_settings(who.user()).await {
            Ok(settings) => settings
                .grant(agent.as_str())
                .is_some_and(|grant| grant.read || grant.write),
            Err(error) => {
                tracing::warn!(error = %report(&error), "a person's memory settings could not be read; the new thread starts with memory off");
                false
            }
        }
    }

    /// Whether a fork of `parent` for `user` with `agent` starts with the switch on. The same conversation of the same
    /// person keeps its switch; one that goes to another agent, or to another person, is a new thread.
    pub(super) async fn fork_has_memory(
        &self,
        who: &impl Requester,
        parent: &ThreadRecord,
        agent: &AgentId,
        outside_words: bool,
    ) -> bool {
        if self.memory_store().is_err() || parent.temporary || outside_words {
            return false;
        }
        if parent.owner == *who.user() && parent.target.agent_id == *agent {
            return parent.job.memory;
        }
        self.starts_with_memory(who, agent).await
    }
}

/// Sets the switch of a thread that is being made, and logs it when that changes it.
pub(super) fn switch_memory(
    next: Snapshot,
    cmds: &mut Vec<orch_core::Command>,
    actor: Actor,
    on: bool,
) -> Result<Snapshot, AppError> {
    let (next, more) = transition(&next, &Input::SetMemory { actor, on })?;
    cmds.extend(more);
    Ok(next)
}

/// Why the agents of `thread` never use the person's notes, whatever its switch says.
fn never_has_memory(thread: &ThreadRecord) -> Option<&'static str> {
    if thread.temporary {
        return Some("a temporary conversation has no memory");
    }
    if thread.child_of.is_some() {
        return Some("a helper's conversation has no memory");
    }
    if thread.hook.is_some() {
        return Some("a conversation an event of a repository started has no memory");
    }
    None
}

impl NoteFailure {
    /// Whether the store could not be reached now, so that asking again can help.
    pub fn is_unavailable(&self) -> bool {
        matches!(
            self,
            NoteFailure::Failed(AppError::Memory(MemoryRefusal::Unavailable))
        )
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn memory(job: u32) -> AgentMemory {
        AgentMemory {
            owner: UserId::new("ana@example.com"),
            thread: ThreadId(uuid::Uuid::from_u128(7)),
            job,
            agent: AgentId::new("coder"),
            switch: ThreadSwitch::On,
            main_caller: true,
            grant: Some(Grant {
                read: true,
                write: false,
            }),
        }
    }

    #[test]
    fn a_repeat_of_a_call_has_the_id_of_the_first_and_another_call_has_not() {
        let first = id_of_call(&memory(1), "c1");
        assert_eq!(first, id_of_call(&memory(1), "c1"));
        assert_ne!(first, id_of_call(&memory(1), "c2"));
        assert_ne!(first, id_of_call(&memory(2), "c1"));
        assert_eq!(first.len(), "m-7f3a1c2e9b4d".len());
        assert!(plausible(&first));
    }

    #[test]
    fn a_grant_to_read_lists_the_read_and_refuses_a_save() {
        let memory = memory(1);
        assert!(memory.lists(MemoryTool::Read));
        assert!(!memory.lists(MemoryTool::Save));
        assert_eq!(
            memory.check(MemoryTool::Save),
            Err(Refusal::Refused(MemoryError::NoGrant))
        );
    }
}
