//! `CloudAgentStore` conformance cases (ADR 0131): the rows of people's cloud agents and the lock of
//! one person's writes. Each case takes a fresh, empty store;
//! [`cloud_agent_store_conformance!`](crate::cloud_agent_store_conformance) runs them all.

use std::collections::BTreeSet;
use std::time::Duration;

use orch_core::{
    Classify, CloudAgentForm, CloudAgentId, CloudAgentKind, ErrorClass, Timestamp, UserId,
};

use crate::{CloudAgentStore, CloudAgentStoreError};

/// The people of one case. Each case names its own, so a store whose lock is wider than one test
/// (Postgres: an advisory lock is the database's, and tests share a database in schemas of their own)
/// never finds a person locked by another test that runs at the same time.
pub struct People(String);

impl People {
    /// People no other case has.
    #[must_use]
    pub fn fresh() -> Self {
        Self(uuid::Uuid::now_v7().simple().to_string())
    }

    /// The person `n` of this case.
    #[must_use]
    pub fn of(&self, n: u8) -> UserId {
        UserId::new(&format!("person-{n}-{}", self.0))
    }
}

/// The id `suffix` of the agent of owner key `n`.
pub fn id(n: u8, suffix: &str) -> CloudAgentId {
    CloudAgentId::new(&format!("{n:024x}"), suffix).unwrap()
}

/// A sound form.
pub fn form(title: &str) -> CloudAgentForm {
    CloudAgentForm {
        kind: CloudAgentKind::Folder,
        title: title.to_owned(),
        description: "One line".to_owned(),
        instructions: "You help.\n".to_owned(),
        model: "m1".to_owned(),
        tool_servers: BTreeSet::from(["websearch".to_owned()]),
    }
}

/// A time `n` seconds after a fixed instant.
pub fn at(n: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + n).unwrap()
}

/// A row reads back as it was written, oldest first, and only for its owner.
pub async fn a_row_reads_back_for_its_owner_alone<S: CloudAgentStore>(s: S) {
    let people = People::fresh();
    s.insert(&people.of(1), &id(1, "bbbbbb"), &form("Second"), at(2))
        .await
        .unwrap();
    s.insert(&people.of(1), &id(1, "aaaaaa"), &form("First"), at(1))
        .await
        .unwrap();
    s.insert(&people.of(2), &id(2, "aaaaaa"), &form("Other"), at(0))
        .await
        .unwrap();
    let rows = s.list(&people.of(1)).await.unwrap();
    let titles: Vec<&str> = rows.iter().map(|r| r.form.title.as_str()).collect();
    assert_eq!(titles, ["First", "Second"]);
    assert_eq!(rows[0].id, id(1, "aaaaaa"));
    assert_eq!(rows[0].form, form("First"));
    assert_eq!(rows[0].created_at, at(1));
    assert!(s.list(&people.of(3)).await.unwrap().is_empty());
}

/// An id that exists is `Exists` and changes nothing.
pub async fn an_id_that_exists_is_refused<S: CloudAgentStore>(s: S) {
    let people = People::fresh();
    s.insert(&people.of(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    let err = s
        .insert(&people.of(1), &id(1, "aaaaaa"), &form("Two"), at(2))
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentStoreError::Exists), "{err:?}");
    assert_eq!(err.class(), ErrorClass::Conflict);
    let rows = s.list(&people.of(1)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].form.title, "One");
}

/// A delete removes the owner's row, and says whether there was one. Another person's delete of
/// the id removes nothing.
pub async fn a_delete_is_the_owners_alone<S: CloudAgentStore>(s: S) {
    let people = People::fresh();
    s.insert(&people.of(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    assert!(!s.delete(&people.of(2), &id(1, "aaaaaa")).await.unwrap());
    assert_eq!(s.list(&people.of(1)).await.unwrap().len(), 1);
    assert!(s.delete(&people.of(1), &id(1, "aaaaaa")).await.unwrap());
    assert!(!s.delete(&people.of(1), &id(1, "aaaaaa")).await.unwrap());
    assert!(s.list(&people.of(1)).await.unwrap().is_empty());
}

/// A second lock of one person waits for the first, and is `Busy` past the wait; the other person's
/// lock is free, and a dropped lock is free again.
pub async fn the_lock_is_one_at_a_time_per_person<S: CloudAgentStore>(s: S) {
    let people = People::fresh();
    let wait = Duration::from_millis(300);
    let first = s.lock(&people.of(1), wait).await.unwrap();
    let started = std::time::Instant::now();
    let err = s.lock(&people.of(1), wait).await.err().unwrap();
    assert!(matches!(err, CloudAgentStoreError::Busy), "{err:?}");
    assert!(started.elapsed() >= wait - Duration::from_millis(50));
    // Somebody else does not wait.
    let other = s.lock(&people.of(2), wait).await.unwrap();
    drop(other);
    drop(first);
    drop(s.lock(&people.of(1), wait).await.unwrap());
}

/// A lock waits for the one before it and takes the place when that one ends.
pub async fn a_waiting_lock_takes_the_place_when_the_first_ends<S: CloudAgentStore>(s: S) {
    let people = People::fresh();
    let first = s.lock(&people.of(1), Duration::from_secs(5)).await.unwrap();
    let waiting = async { s.lock(&people.of(1), Duration::from_secs(10)).await.is_ok() };
    let release = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        drop(first);
    };
    let (got, ()) = tokio::join!(waiting, release);
    assert!(got);
}

/// An update replaces the form of the owner's row and keeps its id and time; another person's update
/// changes nothing and says so.
pub async fn an_update_replaces_the_form_of_the_owners_row_alone<S: CloudAgentStore>(s: S) {
    let people = People::fresh();
    s.insert(&people.of(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    assert!(
        !s.update(&people.of(2), &id(1, "aaaaaa"), &form("Taken"))
            .await
            .unwrap()
    );
    assert!(
        !s.update(&people.of(1), &id(1, "zzzzzz"), &form("Absent"))
            .await
            .unwrap()
    );
    assert!(
        s.update(&people.of(1), &id(1, "aaaaaa"), &form("Two"))
            .await
            .unwrap()
    );
    let rows = s.list(&people.of(1)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].form.title, "Two");
    assert_eq!(rows[0].created_at, at(1));
}
