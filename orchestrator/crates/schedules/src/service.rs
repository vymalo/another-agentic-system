//! Making, listing, reading and deleting a person's schedules.

use orch_core::report;
use orch_core::{
    AgentId, MAX_SCHEDULES, Schedule, ScheduleCredential, ScheduleId, ScheduleRefusal,
    ScheduleSource, ScheduleSpec, ScheduleState, Timestamp, Timetable, UserId,
};
use orch_ports::{
    AgentClient, AgentEndpoint, AgentScheduleError, AgentWhen, ScheduleAnswer, ScheduleCall,
    ScheduleStore,
};

use crate::error::{ScheduleError, schedule_store_error};
use crate::host::ScheduleHost;
use crate::requests::{NewSchedule, TimetableInput};

/// The logic of schedules, over the application that hosts it.
pub struct ScheduleService<'a, H> {
    host: &'a H,
}

impl<'a, H: ScheduleHost> ScheduleService<'a, H> {
    /// The logic of schedules over `host`.
    pub const fn new(host: &'a H) -> Self {
        ScheduleService { host }
    }

    /// Makes a schedule of `owner`'s. The application has checked the person's rights, the agent
    /// and the prompt; `req.agent` is the agent's canonical id and `endpoint` is where it is
    /// reached. `roles` are kept with the schedule as its ceiling: empty for a schedule made with an API
    /// key (`credential`), which holds no roles, and whose key expires at `key_expires_at`.
    ///
    /// The order of the checks left here: the timetable, then the store (the limit).
    ///
    /// # Errors
    /// [`ScheduleError::Refused`] (a rule of the timetable, an agent that does not list
    /// `schedules/v1`, or a first time at or after the expiry of the key); [`ScheduleError::TooMany`].
    pub async fn create(
        &self,
        owner: &UserId,
        credential: ScheduleCredential,
        key_expires_at: Option<Timestamp>,
        roles: Vec<String>,
        endpoint: &AgentEndpoint,
        req: NewSchedule,
    ) -> Result<Schedule, ScheduleError> {
        let agent = req.agent;
        let now = self.host.clock_now();
        let timetable = match req.timetable {
            TimetableInput::Cron { expr, zone } => Timetable::cron(&expr, &zone)?,
            TimetableInput::At(at) => Timetable::at(at, now)?,
        };
        let spec = ScheduleSpec {
            agent,
            prompt: req.prompt,
            timetable,
        };
        spec.check()?;
        // a schedule made with a key ends with the key: one whose first time is after it would never fire
        let first = spec.timetable.first_due(now);
        if let (Some(expires), Some(first)) = (key_expires_at, first)
            && first >= expires
        {
            return Err(ScheduleRefusal::ScheduleOutlivesKey.into());
        }
        let id = ScheduleId::from_entropy(self.host.new_id_bytes());
        let mut schedule = Schedule {
            source: ScheduleSource::Orchestrator,
            id,
            owner: owner.clone(),
            next_due: spec.timetable.first_due(now),
            spec,
            created_at: now,
            last_fired: None,
            thread: None,
            remote: None,
            roles,
            credential,
            state: ScheduleState::Active,
            last_refusal: None,
        };
        let mut at_agent = None;
        // The agent keeps the clock of a schedule it keeps, so the orchestrator could not stop a firing the key no
        // longer allows before the agent ran it: a key's schedule is the orchestrator's alone (design, 4.5).
        let by_key = schedule.credential.key_id().is_some();
        match req.source {
            Some(ScheduleSource::Orchestrator) => {}
            Some(ScheduleSource::Agent) if by_key => {
                return Err(ScheduleRefusal::AgentSchedulesNotForKeys.into());
            }
            Some(ScheduleSource::Agent) => {
                at_agent = Some(self.make_at_agent(endpoint, &schedule).await?);
            }
            None if by_key => {}
            // the agent when it offers, decided on the card of this call: a card that cannot be
            // read, or that does not list the extension, is a schedule of the orchestrator's
            None => {
                if self.host.offers_schedules(endpoint).await {
                    match self.make_at_agent(endpoint, &schedule).await {
                        Ok(record) => at_agent = Some(record),
                        // the card changed between the two reads: plain, as it was before
                        Err(ScheduleError::Refused(
                            orch_core::ScheduleRefusal::AgentSchedulesNotOffered,
                        )) => {}
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        if let Some(record) = &at_agent {
            schedule.source = ScheduleSource::Agent;
            schedule.remote = Some(record.id.clone());
            schedule.next_due = None;
        }
        match self.host.schedule_store().insert_schedule(&schedule).await {
            Ok(()) => {}
            Err(e) => {
                // the agent must not keep a schedule that has no row here: it would fire for no one
                if let Some(record) = &at_agent {
                    self.unmake_at_agent(&schedule.spec.agent, endpoint, &record.id)
                        .await;
                }
                return Err(schedule_store_error(e));
            }
        }
        if let Some(record) = at_agent {
            schedule.next_due = record.next;
            schedule.last_fired = record.last_fired;
        }
        Ok(schedule)
    }

    /// The schedule, made at the agent through `schedules/v1`.
    async fn make_at_agent(
        &self,
        endpoint: &AgentEndpoint,
        schedule: &Schedule,
    ) -> Result<orch_ports::AgentScheduleRecord, ScheduleError> {
        // a person's own agent (provisioned per person) is not the one the registry lists: the
        // schedule would be made at the wrong agent, so such an agent offers none
        if self.host.provisioned_per_person(&schedule.spec.agent) {
            return Err(orch_core::ScheduleRefusal::AgentSchedulesNotOffered.into());
        }
        // the rows are capped at MAX_SCHEDULES: check before the agent holds one for nothing
        let held = self
            .host
            .schedule_store()
            .list_schedules(&schedule.owner, None)
            .await
            .map_err(schedule_store_error)?
            .len();
        if held >= MAX_SCHEDULES {
            return Err(ScheduleError::TooMany {
                limit: MAX_SCHEDULES,
            });
        }
        let when = match &schedule.spec.timetable {
            Timetable::Cron { expr, zone, .. } => AgentWhen::Cron {
                expr: expr.clone(),
                zone: zone.clone(),
            },
            Timetable::At(at) => AgentWhen::At(*at),
        };
        let call = ScheduleCall::Create {
            when,
            prompt: schedule.spec.prompt.clone(),
        };
        match self.host.agent_client().schedule_call(endpoint, call).await {
            Ok(ScheduleAnswer::Created(record)) => Ok(record),
            Ok(_) => Err(ScheduleError::upstream(
                &schedule.spec.agent,
                orch_ports::AgentError::protocol("a create was answered as something else"),
            )),
            Err(e) => Err(agent_schedule_err(&schedule.spec.agent, e)),
        }
    }

    /// Best effort: takes back a schedule the agent made and the store would not keep.
    async fn unmake_at_agent(&self, agent: &AgentId, endpoint: &AgentEndpoint, remote: &str) {
        let call = ScheduleCall::Delete {
            id: remote.to_owned(),
        };
        if let Err(e) = self.host.agent_client().schedule_call(endpoint, call).await {
            tracing::warn!(
                agent = %agent,
                error = %report(&e),
                "a schedule made at an agent could not be taken back"
            );
        }
    }

    /// Fills the agent's own `next` and `last_fired` into the rows it keeps: one `list` per agent,
    /// and only the rows of the caller are looked up in the answer. An agent that cannot answer
    /// leaves its rows as stored (no `next_due`): a listing never fails for it.
    async fn merge_agent_state(&self, rows: &mut [Schedule]) {
        let mut agents: Vec<AgentId> = rows
            .iter()
            .filter(|s| s.source == ScheduleSource::Agent)
            .map(|s| s.spec.agent.clone())
            .collect();
        agents.sort();
        agents.dedup();
        for agent in agents {
            let Ok(Some(endpoint)) = self.host.endpoint_of(&agent).await else {
                continue;
            };
            let listed = match self
                .host
                .agent_client()
                .schedule_call(&endpoint, ScheduleCall::List)
                .await
            {
                Ok(ScheduleAnswer::Listed(listed)) => listed,
                Ok(_) => continue,
                Err(e) => {
                    tracing::warn!(agent = %agent, error = %report(&e), "listing an agent's schedules failed");
                    continue;
                }
            };
            for row in rows
                .iter_mut()
                .filter(|s| s.source == ScheduleSource::Agent && s.spec.agent == agent)
            {
                if let Some(record) = listed.iter().find(|r| Some(&r.id) == row.remote.as_ref()) {
                    // a stopped schedule has no next time, whatever the agent still holds
                    if row.state.is_active() {
                        row.next_due = record.next;
                    }
                    row.last_fired = record.last_fired.or(row.last_fired);
                }
            }
        }
    }

    /// The person's schedules, optionally those of one agent (already canonical).
    pub async fn list(
        &self,
        owner: &UserId,
        agent: Option<&AgentId>,
    ) -> Result<Vec<Schedule>, ScheduleError> {
        let mut rows = self
            .host
            .schedule_store()
            .list_schedules(owner, agent)
            .await
            .map_err(schedule_store_error)?;
        self.merge_agent_state(&mut rows).await;
        Ok(rows)
    }

    /// The person's schedule `id`.
    pub async fn get(&self, owner: &UserId, id: &ScheduleId) -> Result<Schedule, ScheduleError> {
        let found = self
            .host
            .schedule_store()
            .get_schedule(owner, id)
            .await
            .map_err(schedule_store_error)?
            .ok_or(ScheduleError::NotFound)?;
        let mut rows = [found];
        self.merge_agent_state(&mut rows).await;
        let [found] = rows;
        Ok(found)
    }

    /// Deletes the person's schedule. Its thread and the firings in it stay: they are a conversation.
    ///
    /// A schedule the agent keeps is deleted **at the agent first**: when the agent cannot be asked
    /// (it is unreachable, or its live card no longer lists `schedules/v1`) the row stays and the
    /// error says why, so a schedule is never left firing at an agent with no row to delete it by.
    /// An agent that says it holds no such schedule counts as having deleted it.
    pub async fn delete(&self, owner: &UserId, id: &ScheduleId) -> Result<(), ScheduleError> {
        let row = self
            .host
            .schedule_store()
            .get_schedule(owner, id)
            .await
            .map_err(schedule_store_error)?
            .ok_or(ScheduleError::NotFound)?;
        match (row.source, &row.remote) {
            (ScheduleSource::Orchestrator, _) => {}
            (ScheduleSource::Agent, remote) => {
                let remote = remote.clone().ok_or_else(|| {
                    ScheduleError::Internal(
                        "a schedule of an agent has no id at the agent".to_owned(),
                    )
                })?;
                let endpoint = self
                    .host
                    .endpoint_of(&row.spec.agent)
                    .await
                    .map_err(|source| ScheduleError::Registry { source })?
                    .ok_or(orch_core::ScheduleRefusal::UnknownAgent)?;
                match self
                    .host
                    .agent_client()
                    .schedule_call(&endpoint, ScheduleCall::Delete { id: remote })
                    .await
                {
                    Ok(_) | Err(AgentScheduleError::Refused(_)) => {}
                    Err(e) => return Err(agent_schedule_err(&row.spec.agent, e)),
                }
            }
        }
        match self
            .host
            .schedule_store()
            .delete_schedule(owner, id)
            .await
            .map_err(schedule_store_error)?
        {
            true => Ok(()),
            false => Err(ScheduleError::NotFound),
        }
    }
}

/// What a failed call to an agent's schedules is to the person.
fn agent_schedule_err(agent: &AgentId, e: AgentScheduleError) -> ScheduleError {
    match e {
        AgentScheduleError::NotOffered => {
            orch_core::ScheduleRefusal::AgentSchedulesNotOffered.into()
        }
        // the agent's own words are not repeated: they may echo the prompt
        AgentScheduleError::Refused(_) => orch_core::ScheduleRefusal::AgentRefused.into(),
        AgentScheduleError::AtCap(_) => ScheduleError::TooMany {
            limit: MAX_SCHEDULES,
        },
        AgentScheduleError::Malformed { detail } => {
            ScheduleError::upstream(agent, orch_ports::AgentError::protocol(detail))
        }
        AgentScheduleError::Agent(e) => ScheduleError::upstream(agent, e),
        other => {
            ScheduleError::upstream(agent, orch_ports::AgentError::protocol(other.to_string()))
        }
    }
}
