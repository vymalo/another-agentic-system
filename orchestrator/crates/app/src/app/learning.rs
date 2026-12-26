//! Where agents may keep what they learn with a person (`docs/api/memory-v1/learning.md`). **Off unless the `memory`
//! section is written**, as the notes of [`super::memory`] are.
//!
//! An agent keeps its own memory, so the orchestrator cannot stop it from learning: it tells the agent, signed with each
//! message, what the run may do ([`PersonMemory`]). The person's switches are read at that moment, so one that is turned
//! off counts from the next message.
//!
//! | The thread | What the agent is told |
//! |---|---|
//! | is temporary, started by an event of a repository, or somebody other than its owner wrote in it | `none` |
//! | is with an agent of a place where learning is on | `write` |
//! | is with any other agent, or the switches cannot be read | `read` |

use std::collections::BTreeSet;

use orch_core::{AgentId, Learning, LearningPlace, PersonMemory, ThreadId, report};
use orch_ports::{AgentAudience, Ports, RegistryEntry, ThreadStore};

use super::App;
use super::memory::store_error;
use crate::{AppError, Requester};

/// The word a registry tags an agent with that writes code.
const CODING_TAG: &str = "coding";

/// Where an agent works. One that nobody can say more of is one of the ordinary chats, where learning starts off.
fn place_of(entry: Option<&RegistryEntry>) -> LearningPlace {
    let Some(entry) = entry else {
        return LearningPlace::Chats;
    };
    if entry.tags.iter().any(|tag| tag == CODING_TAG) {
        return LearningPlace::Coding;
    }
    match entry.audience {
        AgentAudience::Owner(_) | AgentAudience::Shared { .. } => LearningPlace::Agents,
        AgentAudience::Static
        | AgentAudience::AdminsOnly
        | AgentAudience::Everyone
        | AgentAudience::Roles(_) => LearningPlace::Chats,
    }
}

impl<P: Ports> App<P> {
    /// Where agents may keep what they learn with the caller.
    ///
    /// # Errors
    /// [`AppError::Memory`] for a deployment with no memory or a store that fails, [`AppError::Forbidden`] for an API key.
    pub async fn my_learning(&self, who: &impl Requester) -> Result<Learning, AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        store.memory_learning(who.user()).await.map_err(store_error)
    }

    /// Sets where agents may keep what they learn with the caller, from the next message on. Nothing they learned goes.
    ///
    /// # Errors
    /// As [`my_learning`](Self::my_learning).
    pub async fn set_my_learning(
        &self,
        who: &impl Requester,
        learning: Learning,
    ) -> Result<(), AppError> {
        let store = self.memory_store()?;
        self.person_for_memory(who)?;
        store
            .set_memory_learning(who.user(), learning)
            .await
            .map_err(store_error)
    }

    /// What a run of `agent` in the thread `id` may do with its memory of the thread's owner. `None` in a deployment with
    /// no `memory` section: the agent's own settings decide. What cannot be read never lets an agent learn.
    pub(super) async fn persons_memory(
        &self,
        id: ThreadId,
        agent: &AgentId,
    ) -> Option<PersonMemory> {
        let store = self.memory_store().ok()?;
        let told = async {
            let Some(thread) = self.ports.store().get_thread(None, id).await? else {
                return Ok(PersonMemory::None);
            };
            if self.keeps_nothing(id).await? || !self.is_the_owners_alone(&thread, agent).await? {
                return Ok(PersonMemory::None);
            }
            let learning = store
                .memory_learning(&thread.owner)
                .await
                .map_err(store_error);
            let entry = self.resolve_agent(agent).await;
            Ok(match (learning, entry) {
                (Ok(learning), Ok(entry)) if learning.at(place_of(entry.as_ref())) => {
                    PersonMemory::Write
                }
                (Err(error), _) | (_, Err(error)) => {
                    tracing::warn!(thread = %id, error = %report(&error), "where agents learn could not be read; this run does not");
                    PersonMemory::Read
                }
                _ => PersonMemory::Read,
            })
        };
        Some(told.await.unwrap_or_else(|error: AppError| {
            tracing::warn!(thread = %id, error = %report(&error), "the thread could not be read; this run has no memory");
            PersonMemory::None
        }))
    }

    /// Whether the thread `id`, or one its helper session came from, is temporary.
    async fn keeps_nothing(&self, id: ThreadId) -> Result<bool, AppError> {
        let mut seen = BTreeSet::new();
        let mut next = Some(id);
        while let Some(id) = next.filter(|id| seen.insert(*id)) {
            // a parent that is gone took what was known of it with it
            let Some(thread) = self.ports.store().get_thread(None, id).await? else {
                return Ok(true);
            };
            if thread.temporary {
                return Ok(true);
            }
            next = thread.child_of.map(|of| of.thread);
        }
        Ok(false)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use orch_core::AgentSource;
    use orch_ports::{AgentEndpoint, AgentOwner};

    use super::*;

    #[test]
    fn an_agent_works_where_its_tag_or_its_maker_says() {
        let entry = |tags: &[&str], audience| RegistryEntry {
            endpoint: AgentEndpoint::a2a(AgentId::new("a"), "https://a.example.test/card", None),
            name: "A".to_owned(),
            tags: tags.iter().map(|&tag| tag.to_owned()).collect(),
            origin: AgentSource::Registry,
            audience,
        };
        let owner = || AgentAudience::Owner(AgentOwner::of(&orch_core::UserId::new("ana")));
        for (entry, place) in [
            (
                Some(entry(&["git", "coding"], owner())),
                LearningPlace::Coding,
            ),
            (
                Some(entry(&["coding"], AgentAudience::Everyone)),
                LearningPlace::Coding,
            ),
            (Some(entry(&[], owner())), LearningPlace::Agents),
            (
                Some(entry(&["writing"], AgentAudience::Everyone)),
                LearningPlace::Chats,
            ),
            (
                Some(entry(&[], AgentAudience::Static)),
                LearningPlace::Chats,
            ),
            (None, LearningPlace::Chats),
        ] {
            assert_eq!(place_of(entry.as_ref()), place, "{entry:?}");
        }
    }
}
