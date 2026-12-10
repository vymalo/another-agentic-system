//! What the logic of schedules asks of the application that hosts it.

use std::future::Future;

use orch_core::{AgentId, Timestamp};
use orch_ports::{AgentClient, AgentEndpoint, RegistryError, ScheduleStore};

/// The application behind [`ScheduleService`](crate::ScheduleService): the schedule store, the agent
/// client, the clock and id source, and three answers only it can give about agents. `orch-app`
/// implements it for `App<P>` by delegating to what `App` already has.
///
/// Nothing here names a driver type.
pub trait ScheduleHost: Send + Sync {
    /// Where schedules live.
    type Store: ScheduleStore + Send + Sync;
    /// The client of the agents.
    type Agents: AgentClient;

    /// The schedule store.
    fn schedule_store(&self) -> &Self::Store;

    /// The agent client.
    fn agent_client(&self) -> &Self::Agents;

    /// The time now, from the application's clock.
    fn clock_now(&self) -> Timestamp;

    /// A fresh unique id, as its 16 bytes, from the application's id source.
    fn new_id_bytes(&self) -> [u8; 16];

    /// Where the agent `agent` (or what an alias of it names) is reached, `None` when the registry
    /// lists no such agent.
    fn endpoint_of(
        &self,
        agent: &AgentId,
    ) -> impl Future<Output = Result<Option<AgentEndpoint>, RegistryError>> + Send;

    /// Whether the agent is provisioned per person, so that the registry's endpoint is not the
    /// person's own agent.
    fn provisioned_per_person(&self, agent: &AgentId) -> bool;

    /// Whether the live card of the agent at `endpoint` lists `schedules/v1`, read now and never
    /// cached. A card that cannot be read counts as not listing it.
    fn offers_schedules(&self, endpoint: &AgentEndpoint) -> impl Future<Output = bool> + Send;
}
