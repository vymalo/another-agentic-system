//! The purge sweep finishes the erasure of a deleted thread's **person files** too (ADR 0043,
//! ADR 0128): when the inline purge could not reach the store, or never ran, the purge row still
//! says whose files to erase, and an erased account's rows no longer name the person.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bytes::Bytes;
use orch_app::{
    AccountEraseSettings, App, AppConfig, Dispatcher, MIN_PSEUDONYM_KEY_BYTES, NewThread,
    Permission, Policy, RoleGrant,
};
use orch_core::{ThreadId, ThreadState, UserId};
use orch_ports::memory::{
    MemoryPersonFiles, MemoryStore, MemoryWakeup, ScriptedAgent, ScriptedModel, SeqIds,
};
use orch_ports::{
    AccountSegment, ArtifactError, ArtifactMeta, FileId, FixedRegistry, PersonFileKey, PersonFiles,
    PortSet, Principal, Role, SystemClock, ThreadStore,
};
use orch_workers::{PurgeConfig, PurgeWorker};
use support::*;
use tokio_util::sync::CancellationToken;

const ALICE: &str = "alice@example.com";

/// Person files whose `delete_thread` can be told to fail, for the sweep to finish.
#[derive(Clone, Default)]
struct Files {
    inner: MemoryPersonFiles,
    /// How many of the next `delete_thread` calls fail.
    failing: Arc<AtomicUsize>,
}

impl PersonFiles for Files {
    async fn put(
        &self,
        key: &PersonFileKey,
        bytes: Bytes,
        meta: &ArtifactMeta,
    ) -> Result<(), ArtifactError> {
        self.inner.put(key, bytes, meta).await
    }
    async fn head(&self, key: &PersonFileKey) -> Result<Option<ArtifactMeta>, ArtifactError> {
        self.inner.head(key).await
    }
    async fn get(
        &self,
        key: &PersonFileKey,
        max: u64,
    ) -> Result<Option<(ArtifactMeta, Bytes)>, ArtifactError> {
        self.inner.get(key, max).await
    }
    async fn delete(&self, key: &PersonFileKey) -> Result<(), ArtifactError> {
        self.inner.delete(key).await
    }
    async fn copy(&self, from: &PersonFileKey, to: ThreadId) -> Result<(), ArtifactError> {
        self.inner.copy(from, to).await
    }
    async fn delete_thread(
        &self,
        account: &AccountSegment,
        thread: ThreadId,
    ) -> Result<u64, ArtifactError> {
        if self
            .failing
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
        {
            return Err(ArtifactError::unavailable("the store is down"));
        }
        self.inner.delete_thread(account, thread).await
    }
    async fn delete_account(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        self.inner.delete_account(account).await
    }
    async fn account_bytes(&self, account: &AccountSegment) -> Result<u64, ArtifactError> {
        self.inner.account_bytes(account).await
    }
    async fn list_account(
        &self,
        account: &AccountSegment,
        thread: Option<ThreadId>,
    ) -> Result<Vec<orch_ports::KeptPersonFile>, ArtifactError> {
        self.inner.list_account(account, thread).await
    }
    async fn list_older(
        &self,
        before: jiff::Timestamp,
        after: Option<&PersonFileKey>,
        limit: u32,
    ) -> Result<Vec<PersonFileKey>, ArtifactError> {
        self.inner.list_older(before, after, limit).await
    }
}

type Ports = PortSet<
    MemoryStore,
    MemoryWakeup,
    ScriptedAgent,
    SystemClock,
    SeqIds,
    ScriptedModel,
    FixedRegistry,
    orch_ports::RefuseAll,
    orch_ports::NoArtifacts,
    orch_ports::NoUserTools,
    Files,
>;

fn app_over(w: &World, files: Files) -> Arc<App<Ports>> {
    Arc::new(
        App::new(
            PortSet {
                artifacts: orch_ports::NoArtifacts,
                store: w.store.clone(),
                wakeup: w.wakeup.clone(),
                agents: w.agent.clone(),
                clock: SystemClock,
                ids: w.ids.clone(),
                model: w.model.clone(),
                auth: orch_ports::RefuseAll,
                registry: directory().fixed_registry(),
                user_tools: orch_ports::NoUserTools::off(),
                files,
            },
            directory(),
            AppConfig {
                policy: policy(),
                account_erase: Some(
                    AccountEraseSettings::new(90, "", &[7; MIN_PSEUDONYM_KEY_BYTES]).unwrap(),
                ),
                stream_poll: Duration::from_millis(100),
                ..AppConfig::default()
            },
        )
        .expect("a valid gate"),
    )
}

/// The built-in `user` role, with `account.delete`, which no role holds by default.
fn policy() -> Policy {
    let mut grant = RoleGrant::user();
    grant.permissions.insert(Permission::AccountDelete);
    Policy::new(
        BTreeMap::from([(Role::new("user"), grant)]),
        Some(Role::new("user")),
    )
    .unwrap()
}

fn alice_person() -> Principal {
    Principal {
        subject: None,
        roles: [Role::new("user")].into(),
        ..Principal::of(UserId::new(ALICE))
    }
}

/// A thread of alice's that is at rest, with one file of hers in it.
async fn thread_with_a_file(
    w: &World,
    app: &Arc<App<Ports>>,
    files: &Files,
) -> (ThreadId, PersonFileKey) {
    let alice = alice_person();
    let t = app
        .create_thread(
            &alice,
            NewThread {
                title: None,
                target: target("plain"),
                text: "echo one".to_owned(),
            },
        )
        .await
        .unwrap()
        .id;
    let kept = app
        .store_person_file(&alice, t, None, None, b"private")
        .await
        .unwrap();
    let key = PersonFileKey::new(AccountSegment::of(ALICE), FileId::new(t, *kept.id.sha256()));
    assert!(files.inner.contains(&key));
    at_rest(w, app, t).await;
    (t, key)
}

/// Runs a dispatcher until the thread's turn has ended.
async fn at_rest(w: &World, app: &Arc<App<Ports>>, t: ThreadId) {
    let token = CancellationToken::new();
    let handle = tokio::spawn(Dispatcher::new(Arc::clone(app), fast(), "d1").run(token.clone()));
    let run = Running { handle, token };
    eventually("the turn to end", || async {
        let thread = w.store.get_thread(None, t).await.ok()??;
        (thread.state == ThreadState::Done).then_some(())
    })
    .await;
    run.shutdown().await;
}

#[tokio::test]
async fn the_sweep_erases_the_persons_files_the_inline_purge_could_not() {
    let w = World::new();
    let files = Files::default();
    let app = app_over(&w, files.clone());
    let (t, key) = thread_with_a_file(&w, &app, &files).await;
    files.failing.store(1, Ordering::SeqCst);
    app.delete_thread(&alice_person(), t).await.unwrap();
    assert!(files.inner.contains(&key), "the inline purge failed");
    assert_eq!(app.purges_pending().await.unwrap(), 1);

    let sweep = PurgeWorker::new(Arc::clone(&app), PurgeConfig::default(), "w1");
    assert_eq!(sweep.tick().await, 1);
    assert!(
        !files.inner.contains(&key),
        "the person's file of a deleted thread is erased by the sweep"
    );
    assert_eq!(app.purges_pending().await.unwrap(), 0);
}

#[tokio::test]
async fn the_sweep_erases_the_persons_files_a_crash_after_the_delete_left() {
    let w = World::new();
    let files = Files::default();
    let app = app_over(&w, files.clone());
    let (t, key) = thread_with_a_file(&w, &app, &files).await;
    // the transaction of a delete committed and the process died before it erased the files
    let version = w.store.get_thread(None, t).await.unwrap().unwrap().version;
    w.store
        .delete_threads(
            &UserId::new(ALICE),
            &[(t, version)],
            orch_ports::Removal::Deleted,
            jiff::Timestamp::now(),
        )
        .await
        .unwrap();

    let sweep = PurgeWorker::new(Arc::clone(&app), PurgeConfig::default(), "w1");
    assert_eq!(sweep.tick().await, 1);
    assert!(!files.inner.contains(&key));
    assert_eq!(app.purges_pending().await.unwrap(), 0);
}

#[tokio::test]
async fn an_account_erase_takes_the_persons_name_off_the_purge_rows_that_are_left() {
    let w = World::new();
    let files = Files::default();
    let app = app_over(&w, files.clone());
    let (t, key) = thread_with_a_file(&w, &app, &files).await;
    // a delete whose person-file purge failed leaves a row that names her
    files.failing.store(1, Ordering::SeqCst);
    app.delete_thread(&alice_person(), t).await.unwrap();
    assert_eq!(app.purges_pending().await.unwrap(), 1);

    app.erase_account(&alice_person(), ALICE, ALICE)
        .await
        .unwrap();

    assert!(!files.inner.contains(&key), "the erase takes her files");
    // the row is still due for the thread's own files, and names nobody
    let claims = w
        .store
        .claim_purges("probe", 10, Duration::from_secs(1), jiff::Timestamp::now())
        .await
        .unwrap();
    assert_eq!(claims.len(), 1);
    assert_eq!(claims[0].thread, t);
    assert_eq!(claims[0].owner, None);
}
