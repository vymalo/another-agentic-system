//! A create whose answer is lost (ADR 0131): the platform may have made the agent although the call failed,
//! so its row goes only when the platform is known to hold nothing of that id.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::collections::BTreeSet;
use std::sync::Arc;

use orch_app::{
    AppError, CloudAgentDraw, CloudAgentRefusal, CloudAgentService, CloudAgentSettings,
};
use orch_cell::Cell;
use orch_core::{
    AccountId, CloudAgentForm, CloudAgentId, CloudAgentKind, CloudAgentOffer, CloudAgentState,
    SkillLimits, Timestamp, UserId,
};
use orch_ports::memory::{FixedTier, MemoryCloudAgentStore, MemoryCloudAgents};
use orch_ports::{AgentOwner, CloudAgentRecord, CloudAgents, CloudAgentsError, Principal};

/// How the next create ends.
#[derive(Debug, Clone, Copy, Default)]
enum Create {
    #[default]
    Answered,
    /// The agent is made and the answer is lost.
    Lost,
    /// Nothing is made and the platform cannot be reached.
    Unreachable,
    Exists,
    Refused,
    Invalid,
    Limit,
}

#[derive(Default)]
struct Script {
    create: Create,
    delete_down: bool,
    deletes: usize,
    /// The owner the service gave the last create.
    owner: Option<AgentOwner>,
}

#[derive(Clone, Default)]
struct Platform {
    inner: MemoryCloudAgents,
    script: Arc<Cell<Script>>,
}

impl Platform {
    fn next(&self, create: Create, delete_down: bool) {
        self.script.with(|s| {
            s.create = create;
            s.delete_down = delete_down;
        });
    }
    fn deletes(&self) -> usize {
        self.script.with(|s| s.deletes)
    }
}

impl CloudAgents for Platform {
    async fn create(
        &self,
        owner: &AgentOwner,
        account: &AccountId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
        limit: Option<u32>,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        self.script.with(|s| s.owner = Some(owner.clone()));
        match self.script.with(|s| s.create) {
            Create::Answered => self.inner.create(owner, account, id, form, limit).await,
            Create::Lost => {
                self.inner.create(owner, account, id, form, limit).await?;
                Err(CloudAgentsError::unavailable("the answer was lost"))
            }
            Create::Unreachable => Err(CloudAgentsError::unavailable("down")),
            Create::Exists => {
                // somebody else's agent of that id
                self.inner.create(owner, account, id, form, limit).await?;
                Err(CloudAgentsError::Exists)
            }
            Create::Refused => Err(CloudAgentsError::Refused),
            Create::Invalid => Err(CloudAgentsError::Invalid),
            Create::Limit => Err(CloudAgentsError::Limit {
                limit: 1,
                in_use: 1,
            }),
        }
    }

    async fn list(&self, owner: &AgentOwner) -> Result<Vec<CloudAgentRecord>, CloudAgentsError> {
        self.inner.list(owner).await
    }

    async fn update(
        &self,
        owner: &AgentOwner,
        account: &AccountId,
        id: &CloudAgentId,
        form: &CloudAgentForm,
    ) -> Result<CloudAgentRecord, CloudAgentsError> {
        self.inner.update(owner, account, id, form).await
    }

    async fn delete(&self, owner: &AgentOwner, id: &CloudAgentId) -> Result<(), CloudAgentsError> {
        let down = self.script.with(|s| {
            s.deletes += 1;
            s.delete_down
        });
        if down {
            return Err(CloudAgentsError::unavailable("down"));
        }
        self.inner.delete(owner, id).await
    }
}

struct Rig {
    service: CloudAgentService,
    store: MemoryCloudAgentStore,
    platform: Platform,
}

fn rig() -> Rig {
    let store = MemoryCloudAgentStore::new();
    let platform = Platform::default();
    let offer = CloudAgentOffer {
        kinds: BTreeSet::from([CloudAgentKind::Folder]),
        models: BTreeSet::from(["m1".to_owned()]),
        tool_servers: BTreeSet::new(),
        per_agent_tool_servers: Default::default(),
        skills: SkillLimits::default(),
    };
    let service = CloudAgentService::new(
        store.clone(),
        platform.clone(),
        FixedTier(None),
        CloudAgentSettings::new(offer, None),
    );
    Rig {
        service,
        store,
        platform,
    }
}

fn ann() -> Principal {
    Principal::of(UserId::new("ann"))
}

async fn create(rig: &Rig, n: u8) -> Result<(), AppError> {
    let form = CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: "one".to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::new(),
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    };
    let draw = CloudAgentDraw {
        now: Timestamp::from_second(1_790_000_000 + i64::from(n)).unwrap(),
        entropy: [n; 16],
    };
    rig.service
        .create(&ann(), None, &form, draw)
        .await
        .map(drop)
}

fn refusal(result: Result<(), AppError>) -> CloudAgentRefusal {
    match result {
        Err(AppError::CloudAgent(r)) => r,
        other => panic!("not a cloud agent refusal: {other:?}"),
    }
}

/// How many agents the platform holds for `ann`, whether or not a row names them.
async fn on_platform(rig: &Rig) -> usize {
    match rig.platform.script.with(|s| s.owner.clone()) {
        Some(owner) => rig.platform.inner.list(&owner).await.unwrap().len(),
        None => 0,
    }
}

#[tokio::test]
async fn an_agent_made_by_a_lost_answer_is_deleted_again_and_leaves_no_row() {
    let r = rig();
    r.platform.next(Create::Lost, false);
    assert_eq!(refusal(create(&r, 1).await), CloudAgentRefusal::Unavailable);
    assert_eq!((on_platform(&r).await, r.store.rows()), (0, 0));
}

#[tokio::test]
async fn an_agent_that_cannot_be_deleted_again_keeps_its_row_and_the_person_can_delete_it() {
    let r = rig();
    r.platform.next(Create::Lost, true);
    assert_eq!(refusal(create(&r, 1).await), CloudAgentRefusal::Unavailable);
    assert_eq!((on_platform(&r).await, r.store.rows()), (1, 1));
    r.platform.next(Create::Answered, false);
    let listed = r.service.list(&ann()).await.unwrap();
    r.service
        .delete(&ann(), listed[0].id.as_str())
        .await
        .unwrap();
    assert_eq!((on_platform(&r).await, r.store.rows()), (0, 0));
}

#[tokio::test]
async fn a_platform_that_is_down_leaves_a_failed_row_that_blocks_no_retry() {
    let r = rig();
    r.platform.next(Create::Unreachable, true);
    assert_eq!(refusal(create(&r, 1).await), CloudAgentRefusal::Unavailable);
    let listed = r.service.list(&ann()).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].state, CloudAgentState::Failed);
    r.platform.next(Create::Answered, false);
    create(&r, 2).await.unwrap();
    r.service
        .delete(&ann(), listed[0].id.as_str())
        .await
        .unwrap();
    assert_eq!((on_platform(&r).await, r.store.rows()), (1, 1));
}

#[tokio::test]
async fn an_unreachable_platform_that_answers_the_delete_leaves_no_row() {
    let r = rig();
    r.platform.next(Create::Unreachable, false);
    assert_eq!(refusal(create(&r, 1).await), CloudAgentRefusal::Unavailable);
    assert_eq!((r.platform.deletes(), r.store.rows()), (1, 0));
}

#[tokio::test]
async fn a_clear_refusal_drops_the_row_and_asks_for_no_delete() {
    for (ending, made) in [
        // the agent of that id is not this call's to delete
        (Create::Exists, 1),
        (Create::Refused, 0),
        (Create::Invalid, 0),
        (Create::Limit, 0),
    ] {
        let r = rig();
        r.platform.next(ending, false);
        refusal(create(&r, 1).await);
        assert_eq!(
            (r.platform.deletes(), r.store.rows(), on_platform(&r).await),
            (0, 0, made),
            "{ending:?}"
        );
    }
}
