//! The in-memory member bindings: the reference implementation of the conformance suite
//! (`team_binding_store_conformance!`). The rows live in the thread's entry, so erasing a thread
//! erases them, as the foreign key of the SQL stores does.

use orch_core::{AgentId, MemberName, ThreadId, Timestamp};

use super::MemoryStore;
use crate::{
    BindingUpdate, CONTEXT_TAKEN, MEMBER_AGENT_CHANGED, MemberBinding, StoreError, TeamBindingStore,
};

impl TeamBindingStore for MemoryStore {
    async fn bind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
        agent: &AgentId,
        at: Timestamp,
    ) -> Result<MemberBinding, StoreError> {
        self.with_members(thread, |members| {
            let members = members.ok_or(StoreError::NotFound)?;
            if let Some(held) = members.get(member) {
                if &held.agent_id != agent {
                    return Err(StoreError::Refused(MEMBER_AGENT_CHANGED));
                }
                return Ok(held.clone());
            }
            let binding = MemberBinding {
                thread_id: thread,
                member: member.clone(),
                agent_id: agent.clone(),
                context_id: None,
                task_id: None,
                task_state: None,
                revision: None,
                updated_at: at,
            };
            members.insert(member.clone(), binding.clone());
            Ok(binding)
        })
    }

    async fn get_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> Result<Option<MemberBinding>, StoreError> {
        Ok(self.with_members(thread, |members| {
            members.and_then(|m| m.get(member).cloned())
        }))
    }

    async fn list_member_bindings(
        &self,
        thread: ThreadId,
    ) -> Result<Vec<MemberBinding>, StoreError> {
        Ok(self.with_members(thread, |members| {
            // bytewise by name, as the SQL stores order it
            members.map_or_else(Vec::new, |m| m.values().cloned().collect())
        }))
    }

    async fn update_member_binding(
        &self,
        thread: ThreadId,
        member: &MemberName,
        update: &BindingUpdate,
        at: Timestamp,
    ) -> Result<MemberBinding, StoreError> {
        self.with_members(thread, |members| {
            let members = members.ok_or(StoreError::NotFound)?;
            // An empty context is none, as the thread's own binding reads it.
            let context = update.context_id.as_ref().filter(|c| !c.is_empty());
            let adopts = match (context, members.get(member)) {
                (_, None) => return Err(StoreError::NotFound),
                (Some(context), Some(held)) if held.context_id.is_none() => Some(context),
                _ => None,
            };
            if let Some(context) = adopts
                && members
                    .values()
                    .any(|other| other.context_id.as_deref() == Some(context.as_str()))
            {
                return Err(StoreError::Refused(CONTEXT_TAKEN));
            }
            let adopted = adopts.cloned();
            let held = members.get_mut(member).ok_or(StoreError::NotFound)?;
            if adopted.is_some() {
                held.context_id = adopted;
            }
            if let Some(task) = &update.task_id {
                held.task_id = Some(task.clone());
            }
            if let Some(state) = update.task_state {
                held.task_state = Some(state);
            }
            if let Some(revision) = &update.revision {
                held.revision = Some(revision.clone());
            }
            held.updated_at = at;
            Ok(held.clone())
        })
    }

    async fn unbind_member(
        &self,
        thread: ThreadId,
        member: &MemberName,
    ) -> Result<bool, StoreError> {
        Ok(self.with_members(thread, |members| {
            members.is_some_and(|m| m.remove(member).is_some())
        }))
    }
}
