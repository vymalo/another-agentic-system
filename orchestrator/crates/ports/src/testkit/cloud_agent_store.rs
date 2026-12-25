//! `CloudAgentStore` conformance cases (ADR 0131): the rows of people's cloud agents and the lock of
//! one person's writes. Each case takes a fresh, empty store;
//! [`cloud_agent_store_conformance!`](crate::cloud_agent_store_conformance) runs them all.

use std::collections::BTreeSet;
use std::time::Duration;

use orch_core::{
    Classify, CloudAgentForm, CloudAgentId, CloudAgentKind, ErrorClass, Timestamp, UserId,
};

use crate::{CloudAgentStore, CloudAgentStoreError};

/// The person `n`.
pub fn person(n: u8) -> UserId {
    UserId::new(&format!("person-{n}"))
}

/// A person no other case names, for the lock cases: an adapter's lock can reach past its store (a
/// Postgres advisory lock is one per database, and a shared test database runs other cases, in other
/// schemas, at the same time), so a case that waits on a lock must not share its owner.
pub fn lone_person() -> UserId {
    UserId::new(&format!("lock-{}@test", uuid::Uuid::now_v7().simple()))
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
        skills: Vec::new(),
        role: None,
        tool_bindings: None,
        removed_github_call: orch_core::IgnoredKey,
    }
}

/// A time `n` seconds after a fixed instant.
pub fn at(n: i64) -> Timestamp {
    Timestamp::from_second(1_790_000_000 + n).unwrap()
}

/// A row reads back as it was written, oldest first, and only for its owner.
pub async fn a_row_reads_back_for_its_owner_alone<S: CloudAgentStore>(s: S) {
    s.insert(&person(1), &id(1, "bbbbbb"), &form("Second"), at(2))
        .await
        .unwrap();
    s.insert(&person(1), &id(1, "aaaaaa"), &form("First"), at(1))
        .await
        .unwrap();
    s.insert(&person(2), &id(2, "aaaaaa"), &form("Other"), at(0))
        .await
        .unwrap();
    let rows = s.list(&person(1)).await.unwrap();
    let titles: Vec<&str> = rows.iter().map(|r| r.form.title.as_str()).collect();
    assert_eq!(titles, ["First", "Second"]);
    assert_eq!(rows[0].id, id(1, "aaaaaa"));
    assert_eq!(rows[0].form, form("First"));
    assert_eq!(rows[0].created_at, at(1));
    assert!(s.list(&person(3)).await.unwrap().is_empty());
}

/// An id that exists is `Exists` and changes nothing.
pub async fn an_id_that_exists_is_refused<S: CloudAgentStore>(s: S) {
    s.insert(&person(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    let err = s
        .insert(&person(1), &id(1, "aaaaaa"), &form("Two"), at(2))
        .await
        .unwrap_err();
    assert!(matches!(err, CloudAgentStoreError::Exists), "{err:?}");
    assert_eq!(err.class(), ErrorClass::Conflict);
    let rows = s.list(&person(1)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].form.title, "One");
}

/// A delete removes the owner's row, and says whether there was one. Another person's delete of
/// the id removes nothing.
pub async fn a_delete_is_the_owners_alone<S: CloudAgentStore>(s: S) {
    s.insert(&person(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    assert!(!s.delete(&person(2), &id(1, "aaaaaa")).await.unwrap());
    assert_eq!(s.list(&person(1)).await.unwrap().len(), 1);
    assert!(s.delete(&person(1), &id(1, "aaaaaa")).await.unwrap());
    assert!(!s.delete(&person(1), &id(1, "aaaaaa")).await.unwrap());
    assert!(s.list(&person(1)).await.unwrap().is_empty());
}

/// A second lock of one person waits for the first, and is `Busy` past the wait; the other person's
/// lock is free, and a dropped lock is free again.
pub async fn the_lock_is_one_at_a_time_per_person<S: CloudAgentStore>(s: S) {
    let wait = Duration::from_millis(300);
    let (one, two) = (lone_person(), lone_person());
    let first = s.lock(&one, wait).await.unwrap();
    let started = std::time::Instant::now();
    let err = s.lock(&one, wait).await.err().unwrap();
    assert!(matches!(err, CloudAgentStoreError::Busy), "{err:?}");
    assert!(started.elapsed() >= wait - Duration::from_millis(50));
    // Somebody else does not wait.
    let other = s.lock(&two, wait).await.unwrap();
    drop(other);
    drop(first);
    drop(s.lock(&one, wait).await.unwrap());
}

/// A lock waits for the one before it and takes the place when that one ends.
pub async fn a_waiting_lock_takes_the_place_when_the_first_ends<S: CloudAgentStore>(s: S) {
    let one = lone_person();
    let first = s.lock(&one, Duration::from_secs(5)).await.unwrap();
    let waiting = async { s.lock(&one, Duration::from_secs(10)).await.is_ok() };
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
    s.insert(&person(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    assert!(
        !s.update(&person(2), &id(1, "aaaaaa"), &form("Taken"))
            .await
            .unwrap()
    );
    assert!(
        !s.update(&person(1), &id(1, "zzzzzz"), &form("Absent"))
            .await
            .unwrap()
    );
    assert!(
        s.update(&person(1), &id(1, "aaaaaa"), &form("Two"))
            .await
            .unwrap()
    );
    let rows = s.list(&person(1)).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].form.title, "Two");
    assert_eq!(rows[0].created_at, at(1));
}

/// A form's skills, with their text and files, are kept whole by an insert and replaced whole by an
/// update (ADR 0131, amendment 14).
pub async fn a_forms_skills_are_kept_whole_and_replaced_by_an_update<S: CloudAgentStore>(s: S) {
    let skill = |name: &str, text: &str| orch_core::CloudAgentSkill {
        name: name.to_owned(),
        description: format!("Use for {name}."),
        text: text.to_owned(),
        files: std::collections::BTreeMap::from([(
            "references/a.md".to_owned(),
            "Line one\nLine \"two\"\n".to_owned(),
        )]),
    };
    let mut f = form("One");
    f.skills = vec![
        skill("trip", "# Steps\n\nTab\there.\n"),
        skill("budget", "ü ✓\n"),
    ];
    s.insert(&person(1), &id(1, "aaaaaa"), &f, at(1))
        .await
        .unwrap();
    assert_eq!(s.list(&person(1)).await.unwrap()[0].form, f);
    f.skills = vec![skill("trip", "Changed.\n")];
    assert!(s.update(&person(1), &id(1, "aaaaaa"), &f).await.unwrap());
    assert_eq!(s.list(&person(1)).await.unwrap()[0].form, f);
    f.skills.clear();
    assert!(s.update(&person(1), &id(1, "aaaaaa"), &f).await.unwrap());
    assert!(s.list(&person(1)).await.unwrap()[0].form.skills.is_empty());
}

/// `find` answers the owner and the form of an id, whoever asks, and nothing for an id that is no row.
pub async fn find_answers_the_owner_and_the_form_of_an_id<S: CloudAgentStore>(s: S) {
    s.insert(&person(1), &id(1, "aaaaaa"), &form("One"), at(1))
        .await
        .unwrap();
    s.insert(&person(2), &id(2, "aaaaaa"), &form("Two"), at(2))
        .await
        .unwrap();
    let (owner, found) = s.find(&id(1, "aaaaaa")).await.unwrap().unwrap();
    assert_eq!((owner, found.title.as_str()), (person(1), "One"));
    let (owner, _) = s.find(&id(2, "aaaaaa")).await.unwrap().unwrap();
    assert_eq!(owner, person(2));
    assert!(s.find(&id(1, "zzzzzz")).await.unwrap().is_none());
}

/// The people the store knows are at least the owners of its rows, each once.
pub async fn the_people_are_the_owners_of_the_rows_each_once<S: CloudAgentStore>(s: S) {
    assert!(s.people().await.unwrap().is_empty());
    for (who, suffix) in [(1, "aaaaaa"), (1, "bbbbbb"), (2, "aaaaaa")] {
        s.insert(&person(who), &id(who, suffix), &form("One"), at(1))
            .await
            .unwrap();
    }
    assert_eq!(s.people().await.unwrap(), [person(1), person(2)]);
    assert!(s.delete(&person(2), &id(2, "aaaaaa")).await.unwrap());
    assert_eq!(s.people().await.unwrap(), [person(1)]);
}
