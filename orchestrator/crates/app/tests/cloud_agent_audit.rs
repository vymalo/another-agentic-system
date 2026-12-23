//! The report of cloud agents the platform holds with no row here: what it counts, what it never
//! counts, and that it changes nothing.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::time::Duration;

use orch_app::{CLOUD_AGENT_CONFIRM_AFTER, CloudAgentAudit};
use orch_cell::Cell;
use orch_core::{AccountId, CloudAgentForm, CloudAgentId, CloudAgentState, Timestamp, UserId};
use orch_ports::memory::MemoryCloudAgentStore;
use orch_ports::testkit::cloud_agent_store::form;
use orch_ports::{AgentOwner, CloudAgentRecord, CloudAgentStore, CloudAgents, CloudAgentsError};

/// The platform: each owner's list as the test writes it, and every call that would change something
/// counted.
#[derive(Default)]
struct Script {
    lists: Vec<(AgentOwner, CloudAgentRecord)>,
    /// This owner's list fails.
    down_for: Option<AgentOwner>,
    changes: usize,
    /// A row removed when the list is answered: a delete that ends while the pass runs.
    removes: Option<(UserId, CloudAgentId)>,
}

#[derive(Clone, Default)]
struct Platform {
    script: std::sync::Arc<Cell<Script>>,
    rows: MemoryCloudAgentStore,
}

impl Platform {
    fn holds(&self, who: &UserId, id: &CloudAgentId) {
        self.holds_as(who, id, CloudAgentState::Ready);
    }
    fn holds_as(&self, who: &UserId, id: &CloudAgentId, state: CloudAgentState) {
        let mut record = CloudAgentRecord::starting(id.clone(), &form("A"));
        record.state = state;
        let owner = AgentOwner::of(who);
        self.script.with(|s| s.lists.push((owner, record)));
    }
    fn gone(&self, id: &CloudAgentId) {
        self.script.with(|s| s.lists.retain(|(_, r)| r.id != *id));
    }
    fn changed(&self) -> Result<CloudAgentRecord, CloudAgentsError> {
        self.script.with(|s| s.changes += 1);
        Err(CloudAgentsError::Refused)
    }
}

impl CloudAgents for Platform {
    async fn create(
        &self,
        _: &AgentOwner,
        _: &AccountId,
        _: &CloudAgentId,
        _: &CloudAgentForm,
        _: Option<u32>,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        self.changed()
    }
    async fn update(
        &self,
        _: &AgentOwner,
        _: &AccountId,
        _: &CloudAgentId,
        _: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        self.changed()
    }
    async fn delete(&self, _: &AgentOwner, _: &CloudAgentId) -> Result<(), CloudAgentsError> {
        self.changed().map(|_| ())
    }
    async fn list(&self, owner: &AgentOwner) -> Result<Vec<CloudAgentRecord>, CloudAgentsError> {
        let (down, list, removes) = self.script.with(|s| {
            let list: Vec<CloudAgentRecord> = s
                .lists
                .iter()
                .filter(|(o, _)| o == owner)
                .map(|(_, r)| r.clone())
                .collect();
            (s.down_for.as_ref() == Some(owner), list, s.removes.take())
        });
        if let Some((who, id)) = removes {
            self.rows.delete(&who, &id).await.unwrap();
        }
        if down {
            return Err(CloudAgentsError::unavailable("down"));
        }
        Ok(list)
    }
}

fn person(n: u8) -> UserId {
    UserId::new(&format!("person-{n}"))
}

fn agent(n: u8, suffix: &str) -> CloudAgentId {
    CloudAgentId::new(AgentOwner::of(&person(n)).as_str(), suffix).unwrap()
}

struct Rig {
    audit: CloudAgentAudit,
    rows: MemoryCloudAgentStore,
    platform: Platform,
    now: Cell<i64>,
}

impl Rig {
    async fn row(&self, n: u8, suffix: &str) {
        let at = Timestamp::from_second(1).unwrap();
        self.rows
            .insert(&person(n), &agent(n, suffix), &form("A"), at)
            .await
            .unwrap();
    }
    async fn pass(&self) -> Option<u64> {
        let now = self.now.with(|n| *n);
        self.audit
            .pass(|| Timestamp::from_second(now).unwrap(), Duration::ZERO)
            .await;
        self.audit.count()
    }
    fn later(&self, by: Duration) {
        self.now
            .with(|n| *n += i64::try_from(by.as_secs()).unwrap());
    }
    /// A pass, the bound, and a second pass.
    async fn two_passes(&self) -> Option<u64> {
        assert_eq!(self.pass().await, None, "one look cannot confirm anything");
        self.later(CLOUD_AGENT_CONFIRM_AFTER);
        self.pass().await
    }
}

/// Persons 1 and 2 each have a row, `aaaaaa`, whose agent the platform holds.
async fn rig() -> Rig {
    let rows = MemoryCloudAgentStore::new();
    let platform = Platform {
        rows: rows.clone(),
        ..Platform::default()
    };
    let rig = Rig {
        audit: CloudAgentAudit::new(rows.clone(), platform.clone()),
        rows,
        platform,
        now: Cell::new(1_000_000),
    };
    for n in [1, 2] {
        rig.row(n, "aaaaaa").await;
        rig.platform.holds(&person(n), &agent(n, "aaaaaa"));
    }
    rig
}

fn changes(rig: &Rig) -> usize {
    rig.platform.script.with(|s| s.changes)
}

#[tokio::test]
async fn an_agent_with_no_row_is_counted_after_two_looks_and_nothing_is_changed() {
    let rig = rig().await;
    rig.platform.holds(&person(1), &agent(1, "bbbbbb"));
    assert_eq!(rig.two_passes().await, Some(1));
    assert_eq!(changes(&rig), 0);
    assert_eq!(rig.rows.rows(), 2);
}

#[tokio::test]
async fn an_agent_with_a_row_is_not_counted() {
    let rig = rig().await;
    assert_eq!(rig.two_passes().await, Some(0));
    assert_eq!(changes(&rig), 0);
}

#[tokio::test]
async fn an_agent_seen_for_less_than_the_bound_is_not_counted() {
    let rig = rig().await;
    assert_eq!(rig.two_passes().await, Some(0));
    rig.platform.holds(&person(1), &agent(1, "bbbbbb"));
    assert_eq!(rig.pass().await, Some(0));
    rig.later(CLOUD_AGENT_CONFIRM_AFTER - Duration::from_secs(1));
    assert_eq!(rig.pass().await, Some(0));
    rig.later(Duration::from_secs(1));
    assert_eq!(rig.pass().await, Some(1));
}

#[tokio::test]
async fn an_agent_that_went_between_two_looks_is_not_counted() {
    let rig = rig().await;
    rig.platform.holds(&person(1), &agent(1, "bbbbbb"));
    assert_eq!(rig.pass().await, None);
    rig.platform.gone(&agent(1, "bbbbbb"));
    rig.later(CLOUD_AGENT_CONFIRM_AFTER);
    assert_eq!(rig.pass().await, Some(0));
}

#[tokio::test]
async fn an_agent_of_another_origin_is_not_counted() {
    let rig = rig().await;
    // listed for person 1 under an id that carries another owner
    rig.platform.holds(&person(1), &agent(3, "bbbbbb"));
    // and an agent of a person this database does not know
    rig.platform.holds(&person(4), &agent(4, "bbbbbb"));
    assert_eq!(rig.two_passes().await, Some(0));
}

#[tokio::test]
async fn a_delete_that_is_running_is_no_hit() {
    let rig = rig().await;
    // the platform still lists it as going, and its row is already away
    rig.platform
        .holds_as(&person(1), &agent(1, "bbbbbb"), CloudAgentState::Deleting);
    assert_eq!(rig.two_passes().await, Some(0));
    // and a delete that ends between the list and the read of the rows
    rig.platform.script.with(|s| {
        s.removes = Some((person(1), agent(1, "aaaaaa")));
    });
    assert_eq!(rig.pass().await, Some(0));
    rig.platform.gone(&agent(1, "aaaaaa"));
    rig.later(CLOUD_AGENT_CONFIRM_AFTER);
    assert_eq!(rig.pass().await, Some(0));
}

#[tokio::test]
async fn one_list_that_fails_makes_the_whole_pass_unknown() {
    let rig = rig().await;
    rig.platform.holds(&person(1), &agent(1, "bbbbbb"));
    assert_eq!(rig.two_passes().await, Some(1));
    rig.platform
        .script
        .with(|s| s.down_for = Some(AgentOwner::of(&person(2))));
    assert_eq!(rig.pass().await, None, "half a list is not a count");
    rig.platform.script.with(|s| s.down_for = None);
    assert_eq!(rig.pass().await, Some(1));
}

#[tokio::test]
async fn rows_that_cannot_be_read_make_the_pass_unknown() {
    let rig = rig().await;
    rig.platform.holds(&person(1), &agent(1, "bbbbbb"));
    rig.rows.set_unavailable(true);
    assert_eq!(rig.pass().await, None);
    rig.later(CLOUD_AGENT_CONFIRM_AFTER);
    assert_eq!(rig.pass().await, None);
    rig.rows.set_unavailable(false);
    // nothing was seen while the rows were away: it is looked at twice from here
    assert_eq!(rig.two_passes().await, Some(1));
    assert_eq!(changes(&rig), 0);
}
