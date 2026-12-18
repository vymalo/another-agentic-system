//! The in-memory schedules: the reference implementation of `schedule_store_conformance!`.

use std::collections::BTreeMap;

use orch_core::{
    AgentId, FiringRefusal, LastRefusal, MAX_SCHEDULES, Schedule, ScheduleCredential, ScheduleId,
    ScheduleSource, ScheduleState, StoppedReason, ThreadId, Timestamp, UserId,
};

use super::MemoryStore;
use crate::{FIRING_LEASE, FiringId, ScheduleStore, ScheduleStoreError};

/// Every person's schedules, ordered by id.
#[derive(Debug, Default)]
pub(super) struct ScheduleShelf {
    rows: BTreeMap<ScheduleId, Schedule>,
    /// The stopped schedules whose copy at the agent was deleted.
    reaped: std::collections::BTreeSet<ScheduleId>,
    /// The firings not yet ended: the schedule and the instant the lease runs out.
    in_flight: BTreeMap<FiringId, (ScheduleId, Timestamp)>,
}

impl ScheduleStore for MemoryStore {
    async fn insert_schedule(&self, schedule: &Schedule) -> Result<(), ScheduleStoreError> {
        self.schedules.with(|shelf| {
            if shelf.rows.contains_key(&schedule.id) {
                return Err(ScheduleStoreError::Exists);
            }
            let held = shelf
                .rows
                .values()
                .filter(|s| s.owner == schedule.owner)
                .count();
            if held >= MAX_SCHEDULES {
                return Err(ScheduleStoreError::TooMany {
                    limit: MAX_SCHEDULES,
                });
            }
            shelf.rows.insert(schedule.id.clone(), schedule.clone());
            Ok(())
        })
    }

    async fn get_schedule(
        &self,
        owner: &UserId,
        id: &ScheduleId,
    ) -> Result<Option<Schedule>, ScheduleStoreError> {
        Ok(self
            .schedules
            .with(|shelf| shelf.rows.get(id).filter(|s| &s.owner == owner).cloned()))
    }

    async fn list_schedules(
        &self,
        owner: &UserId,
        agent: Option<&AgentId>,
    ) -> Result<Vec<Schedule>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            shelf
                .rows
                .values()
                .filter(|s| &s.owner == owner && agent.is_none_or(|a| &s.spec.agent == a))
                .cloned()
                .collect()
        }))
    }

    async fn delete_schedule(
        &self,
        owner: &UserId,
        id: &ScheduleId,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            if shelf.rows.get(id).is_some_and(|s| &s.owner == owner) {
                shelf.rows.remove(id).is_some()
            } else {
                false
            }
        }))
    }

    async fn due_schedules(
        &self,
        now: Timestamp,
        limit: u32,
    ) -> Result<Vec<Schedule>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            let mut due: Vec<Schedule> = shelf
                .rows
                .values()
                .filter(|s| s.state.is_active() && s.next_due.is_some_and(|at| at <= now))
                .cloned()
                .collect();
            due.sort_by(|a, b| a.next_due.cmp(&b.next_due).then_with(|| a.id.cmp(&b.id)));
            due.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
            due
        }))
    }

    async fn claim_schedule(
        &self,
        id: &ScheduleId,
        armed: Timestamp,
        next: Option<Timestamp>,
        fired: Timestamp,
    ) -> Result<Option<(Schedule, FiringId)>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            let row = shelf.rows.get_mut(id)?;
            if !row.state.is_active() || row.next_due != Some(armed) {
                return None;
            }
            row.next_due = next;
            row.last_fired = Some(fired);
            let claimed = row.clone();
            let lease = fired.checked_add(FIRING_LEASE).unwrap_or(fired);
            let firing = FiringId::generate();
            shelf.in_flight.insert(firing, (id.clone(), lease));
            Some((claimed, firing))
        }))
    }

    async fn end_firing(
        &self,
        id: &ScheduleId,
        firing: &FiringId,
        succeeded: bool,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            shelf.in_flight.remove(firing);
            match shelf.rows.get_mut(id) {
                Some(row) => {
                    if succeeded {
                        row.last_refusal = None;
                    }
                    true
                }
                None => false,
            }
        }))
    }

    async fn firings_in_flight(
        &self,
        owner: &UserId,
        now: Timestamp,
    ) -> Result<u64, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            shelf
                .in_flight
                .iter()
                .filter(|(_, (id, until))| {
                    *until > now && shelf.rows.get(id).is_some_and(|s| &s.owner == owner)
                })
                .count() as u64
        }))
    }

    async fn begin_firing(
        &self,
        id: &ScheduleId,
        now: Timestamp,
    ) -> Result<Option<FiringId>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            if !shelf.rows.get(id).is_some_and(|s| s.state.is_active()) {
                return None;
            }
            let lease = now.checked_add(FIRING_LEASE).unwrap_or(now);
            let firing = FiringId::generate();
            shelf.in_flight.insert(firing, (id.clone(), lease));
            Some(firing)
        }))
    }

    async fn spend_unfired(
        &self,
        id: &ScheduleId,
        armed: Timestamp,
        at: Timestamp,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| match shelf.rows.get_mut(id) {
            Some(row) if row.state.is_active() && row.next_due == Some(armed) => {
                row.next_due = None;
                row.state = ScheduleState::Stopped {
                    reason: StoppedReason::Missed,
                    at,
                };
                true
            }
            _ => false,
        }))
    }

    async fn stop_schedule(
        &self,
        id: &ScheduleId,
        reason: StoppedReason,
        at: Timestamp,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| match shelf.rows.get_mut(id) {
            Some(row) if row.state.is_active() => {
                row.state = ScheduleState::Stopped { reason, at };
                row.next_due = None;
                true
            }
            _ => false,
        }))
    }

    async fn stop_by_credential(
        &self,
        owner: &UserId,
        key: uuid::Uuid,
        reason: StoppedReason,
        at: Timestamp,
    ) -> Result<u64, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            let mut stopped = 0;
            for row in shelf.rows.values_mut().filter(|s| {
                &s.owner == owner
                    && s.state.is_active()
                    && s.credential == ScheduleCredential::ApiKey(key)
            }) {
                row.state = ScheduleState::Stopped { reason, at };
                row.next_due = None;
                stopped += 1;
            }
            stopped
        }))
    }

    async fn stop_all_of(
        &self,
        owner: &UserId,
        reason: StoppedReason,
        at: Timestamp,
    ) -> Result<u64, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            let mut stopped = 0;
            for row in shelf
                .rows
                .values_mut()
                .filter(|s| &s.owner == owner && s.state.is_active())
            {
                row.state = ScheduleState::Stopped { reason, at };
                row.next_due = None;
                stopped += 1;
            }
            stopped
        }))
    }

    async fn stopped_agent_schedules(
        &self,
        limit: u32,
    ) -> Result<Vec<Schedule>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            shelf
                .rows
                .values()
                .filter(|s| {
                    s.source == ScheduleSource::Agent
                        && !s.state.is_active()
                        && !shelf.reaped.contains(&s.id)
                })
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .cloned()
                .collect()
        }))
    }

    async fn mark_agent_copy_deleted(
        &self,
        id: &ScheduleId,
        _at: Timestamp,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            let stopped_agent = shelf
                .rows
                .get(id)
                .is_some_and(|s| s.source == ScheduleSource::Agent && !s.state.is_active());
            stopped_agent && shelf.reaped.insert(id.clone())
        }))
    }

    async fn record_refusal(
        &self,
        id: &ScheduleId,
        reason: FiringRefusal,
        at: Timestamp,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| match shelf.rows.get_mut(id) {
            Some(row) => {
                row.last_refusal = Some(LastRefusal { reason, at });
                true
            }
            None => false,
        }))
    }

    async fn skip_schedule(
        &self,
        id: &ScheduleId,
        armed: Timestamp,
        next: Option<Timestamp>,
        at: Timestamp,
    ) -> Result<Option<Schedule>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            let row = shelf.rows.get_mut(id)?;
            if row.next_due != Some(armed) {
                return None;
            }
            row.next_due = next;
            if next.is_none() {
                row.state = ScheduleState::Stopped {
                    reason: StoppedReason::Missed,
                    at,
                };
            }
            Some(row.clone())
        }))
    }

    async fn agent_schedules(&self, limit: u32) -> Result<Vec<Schedule>, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| {
            shelf
                .rows
                .values()
                .filter(|s| s.source == ScheduleSource::Agent)
                .take(usize::try_from(limit).unwrap_or(usize::MAX))
                .cloned()
                .collect()
        }))
    }

    async fn bind_schedule_thread(
        &self,
        id: &ScheduleId,
        thread: ThreadId,
    ) -> Result<bool, ScheduleStoreError> {
        Ok(self.schedules.with(|shelf| match shelf.rows.get_mut(id) {
            Some(row) if row.thread.is_none() => {
                row.thread = Some(thread);
                true
            }
            _ => false,
        }))
    }
}
