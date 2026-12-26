//! The port conformance testkit against Postgres. Skipped unless `ORCH_TEST_DATABASE_URL`
//! is set; each case runs in its own schema.
#![allow(missing_docs)]

mod support;

use std::time::Duration;

use orch_store_postgres::sql::query;
use orch_store_postgres::{
    PgAccountLinks, PgApiKeys, PgPendingAuthorizations, PgPersonBlocks, PgPersonRoles,
    PgProfileAssignments, PgRateLimiter, PgSignupInvites, PgSignupProofs, PgSkillLibrary, PgStore,
    PgUserToolServers, PgWakeup,
};
use support::TestDb;

async fn make_store() -> Option<PgStore> {
    Some(TestDb::new().await?.store().await)
}

async fn make_wakeup() -> Option<PgWakeup> {
    let db = TestDb::new().await?;
    let wakeup = db.wakeup("orch-test-wakeup", 4).await;
    assert!(
        wakeup.wait_listening(Duration::from_secs(10)).await,
        "listener did not attach"
    );
    Some(wakeup)
}

/// The definitions of people's servers: the table is created by the store's migrations, the adapter
/// shares the store's pool.
async fn make_user_tool_servers() -> Option<PgUserToolServers> {
    let store = TestDb::new().await?.store().await;
    Some(PgUserToolServers::from_pool(store.pool().clone()))
}

/// The authorizations that have begun: the table is created by the store's migrations, the adapter
/// shares the store's pool.
async fn make_pending_authorizations() -> Option<PgPendingAuthorizations> {
    let store = TestDb::new().await?.store().await;
    Some(PgPendingAuthorizations::from_pool(store.pool().clone()))
}

/// Who linked which external account: the table is created by the store's migrations, the adapter
/// shares the store's pool.
async fn make_account_links() -> Option<PgAccountLinks> {
    let store = TestDb::new().await?.store().await;
    Some(PgAccountLinks::from_pool(store.pool().clone()))
}

/// The keys people made: the table is created by the store's migrations, the adapter shares the
/// store's pool.
async fn make_api_keys() -> Option<PgApiKeys> {
    let store = TestDb::new().await?.store().await;
    Some(PgApiKeys::from_pool(store.pool().clone()))
}

/// Closes the pool, so every later call fails as an unreachable database does.
async fn break_pending_authorizations(store: &PgPendingAuthorizations) {
    store.pool().close().await;
}

/// The log as a build without the ledger left it (ADR 0065): the rows are gone and no thread has
/// been gone through.
async fn forget_ledger(store: &PgStore) {
    query("DELETE FROM usage_tasks")
        .execute(store.pool())
        .await
        .unwrap_or_else(|e| panic!("empty the ledger: {e}"));
    query("UPDATE threads SET usage_through = 0")
        .execute(store.pool())
        .await
        .unwrap_or_else(|e| panic!("mark no thread as gone through: {e}"));
}

/// The log as a build without the search index left it (ADR 0068): the rows are gone, no title is
/// indexed and no thread has been gone through.
async fn forget_index(store: &PgStore) {
    query("DELETE FROM message_terms")
        .execute(store.pool())
        .await
        .unwrap_or_else(|e| panic!("empty the index: {e}"));
    query("UPDATE threads SET search_through = 0, title_terms = NULL, description_terms = NULL")
        .execute(store.pool())
        .await
        .unwrap_or_else(|e| panic!("mark no thread as gone through: {e}"));
}

orch_ports::thread_store_conformance!(make_store);
orch_ports::usage_ledger_conformance!(make_store, forget = forget_ledger);
/// An index made under an older fold version (ADR 0068): every thread's stored version is lower and the
/// keys it holds are ones no query makes, as keys of other rules would be.
async fn age_index(store: &PgStore) {
    query("UPDATE message_terms SET terms = array_to_tsvector(ARRAY['zzzold'])")
        .execute(store.pool())
        .await
        .unwrap_or_else(|e| panic!("write keys of other rules: {e}"));
    query(
        "UPDATE threads SET search_fold = search_fold - 1, \
         title_terms = array_to_tsvector(ARRAY['zzzold']), \
         description_terms = array_to_tsvector(ARRAY['zzzold'])",
    )
    .execute(store.pool())
    .await
    .unwrap_or_else(|e| panic!("lower the fold version: {e}"));
}

orch_ports::thread_search_conformance!(make_store, forget = forget_index, age = age_index);
orch_ports::wakeup_conformance!(make_wakeup);
orch_ports::user_tool_server_store_conformance!(make_user_tool_servers);
orch_ports::pending_authorizations_conformance!(
    make_pending_authorizations,
    breaker = break_pending_authorizations
);
orch_ports::account_links_conformance!(make_account_links);
orch_ports::api_keys_conformance!(make_api_keys);

/// The roles people were last seen with: the table is created by the store's migrations, the adapter
/// shares the store's pool.
async fn make_person_roles() -> Option<PgPersonRoles> {
    let store = TestDb::new().await?.store().await;
    Some(PgPersonRoles::from_pool(store.pool().clone()))
}

orch_ports::person_roles_conformance!(make_person_roles);

/// The invitations of the sign-up gate: the tables are created by the store's migrations, the adapter
/// shares the store's pool.
async fn make_signup_invites() -> Option<PgSignupInvites> {
    let store = TestDb::new().await?.store().await;
    Some(PgSignupInvites::from_pool(store.pool().clone()))
}

orch_ports::signup_conformance!(make_signup_invites);

/// The people the operator's hook allowed: the table is created by the store's migrations, the adapter shares
/// the store's pool.
async fn make_signup_proofs() -> Option<PgSignupProofs> {
    let store = TestDb::new().await?.store().await;
    Some(PgSignupProofs::from_pool(store.pool().clone()))
}

orch_ports::signup_proofs_conformance!(make_signup_proofs);

/// The blocks of the kill switch: the table is created by the store's migrations, the adapter shares the
/// store's pool.
async fn make_person_blocks() -> Option<PgPersonBlocks> {
    let store = TestDb::new().await?.store().await;
    Some(PgPersonBlocks::from_pool(store.pool().clone()))
}

orch_ports::blocks_conformance!(make_person_blocks);

/// The profile assignments of the `limits` section: the table is created by the store's migrations, the adapter
/// shares the store's pool.
async fn make_person_profiles() -> Option<PgProfileAssignments> {
    let store = TestDb::new().await?.store().await;
    Some(PgProfileAssignments::from_pool(store.pool().clone()))
}

orch_ports::profiles_conformance!(make_person_profiles);

/// People's own skills: the table is created by the store's migrations, the adapter shares the store's pool.
async fn make_skill_library() -> Option<PgSkillLibrary> {
    let store = TestDb::new().await?.store().await;
    Some(PgSkillLibrary::from_pool(store.pool().clone()))
}

orch_ports::skill_library_conformance!(make_skill_library);

/// The token buckets: the table is created by the store's migrations, the adapter shares the store's pool.
async fn make_rate_limiter() -> Option<PgRateLimiter> {
    let store = TestDb::new().await?.store().await;
    Some(PgRateLimiter::from_pool(store.pool().clone()))
}

orch_ports::rate_limiter_conformance!(make_rate_limiter);

orch_ports::comment_store_conformance!(make_store);
