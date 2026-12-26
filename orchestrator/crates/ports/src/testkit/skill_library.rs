//! `SkillLibrary` conformance cases: what the application relies on from any skill library (ADR 0140), stated once and
//! run against the in-memory library and every adapter.
//!
//! An implementation supplies a fresh or shared library (`async fn() -> Option<S>`; `None` skips the suite). Each case
//! uses people and ids of its own and gives up after 60 seconds. Time is the caller's.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use jiff::{SignedDuration, Timestamp};
use orch_core::skill_library::{SkillDraft, SkillId, SkillRevision, SkillSource};
use orch_core::{CloudAgentSkill, UserId};
use uuid::Uuid;

use crate::{LibraryQuery, LibraryRoom, SkillLibrary, SkillLibraryError};

const CASE_TIMEOUT: Duration = Duration::from_secs(60);
const SENTINEL: &str = "sentinel-7c1e-this-must-never-be-printed";
const ROOM: LibraryRoom = LibraryRoom {
    skills: 1000,
    bytes: 1024 * 1024,
};

async fn within<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(CASE_TIMEOUT, f)
        .await
        .expect("the case took too long")
}

fn person() -> UserId {
    UserId::new(&format!("{}@example.test", Uuid::now_v7()))
}

fn id() -> SkillId {
    SkillId::from_entropy(*Uuid::now_v7().as_bytes())
}

fn t0() -> Timestamp {
    Timestamp::from_second(1_790_000_000).expect("a timestamp")
}

fn draft(name: &str, text: &str) -> SkillDraft {
    SkillDraft {
        title: format!("The {name}"),
        skill: CloudAgentSkill {
            name: name.to_owned(),
            description: format!("When {name} is due"),
            text: text.to_owned(),
            files: BTreeMap::from([("references/a.md".to_owned(), "More — é.".to_owned())]),
        },
        source: SkillSource::Github {
            repository: "acme/skills".to_owned(),
            path: format!("skills/{name}"),
            commit: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        },
    }
}

fn all() -> LibraryQuery {
    LibraryQuery {
        limit: 100,
        ..LibraryQuery::default()
    }
}

/// A saved skill reads back whole, and only for its owner.
pub async fn a_saved_skill_reads_back_whole_and_only_for_its_owner<S: SkillLibrary>(store: S) {
    within(async {
        let (alice, bob, skill) = (person(), person(), id());
        let kept = draft("notes", "Write them.\n");
        let saved = store
            .insert(&alice, &skill, &kept, ROOM, t0())
            .await
            .unwrap();
        assert_eq!(
            (&saved.id, &saved.draft, saved.updated_at),
            (&skill, &kept, t0())
        );
        assert_eq!(
            store.get(&alice, &skill).await.unwrap(),
            Some(saved.clone())
        );
        assert_eq!(store.get(&bob, &skill).await.unwrap(), None);
        assert!(store.list(&bob, &all()).await.unwrap().items.is_empty());
        let other = store
            .replace(&bob, &skill, &kept, saved.revision, ROOM, t0())
            .await;
        assert!(matches!(other, Err(SkillLibraryError::NotFound)));
        let other = store.delete(&bob, &skill, None).await;
        assert!(matches!(other, Err(SkillLibraryError::NotFound)));
        assert_eq!(store.get(&alice, &skill).await.unwrap(), Some(saved));
        // the same name is free for somebody else, the same id is not
        store.insert(&bob, &id(), &kept, ROOM, t0()).await.unwrap();
        let taken = store
            .insert(&bob, &skill, &draft("other", "x"), ROOM, t0())
            .await;
        assert!(matches!(taken, Err(SkillLibraryError::Exists)));
    })
    .await;
}

/// The room and the name are kept, and the refusals come in the order the port promises.
pub async fn the_room_and_the_name_are_kept<S: SkillLibrary>(store: S) {
    within(async {
        let alice = person();
        let one = draft("one", "x");
        let size = one.skill.size_bytes();
        let room = LibraryRoom {
            skills: 2,
            bytes: size * 2,
        };
        let first = id();
        let saved = store
            .insert(&alice, &first, &one, room, t0())
            .await
            .unwrap();
        let again = store.insert(&alice, &id(), &one, room, t0()).await;
        assert!(matches!(again, Err(SkillLibraryError::NameTaken)));
        let heavy = draft("two", "xx");
        let full = store.insert(&alice, &id(), &heavy, room, t0()).await;
        assert!(matches!(full, Err(SkillLibraryError::Full)));
        store
            .insert(&alice, &id(), &draft("two", "x"), room, t0())
            .await
            .unwrap();
        let third = store
            .insert(&alice, &id(), &draft("tri", "x"), room, t0())
            .await;
        assert!(matches!(third, Err(SkillLibraryError::TooMany)));
        // a change may not grow past the room, and one that shrinks is kept even in a library that is over it
        let grown = store
            .replace(
                &alice,
                &first,
                &draft("one", "xx"),
                saved.revision,
                room,
                t0(),
            )
            .await;
        assert!(matches!(grown, Err(SkillLibraryError::Full)));
        let small = LibraryRoom {
            skills: 1,
            bytes: 1,
        };
        store
            .replace(
                &alice,
                &first,
                &draft("one", "y"),
                saved.revision,
                small,
                t0(),
            )
            .await
            .unwrap();
    })
    .await;
}

/// Of many writers at once, none takes the library past its room, and a name is kept once.
pub async fn writers_at_once_keep_to_the_room<S: SkillLibrary>(store: S) {
    within(async {
        let store = Arc::new(store);
        let alice = person();
        let room = LibraryRoom {
            skills: 4,
            bytes: 1024 * 1024,
        };
        let mut tasks = Vec::new();
        for n in 0..16 {
            let (store, alice) = (Arc::clone(&store), alice.clone());
            // two writers for each name
            tasks.push(tokio::spawn(async move {
                store
                    .insert(
                        &alice,
                        &id(),
                        &draft(&format!("n{}", n / 2), "x"),
                        room,
                        t0(),
                    )
                    .await
            }));
        }
        let mut kept = 0;
        for task in tasks {
            match task.await.unwrap() {
                Ok(_) => kept += 1,
                Err(SkillLibraryError::TooMany | SkillLibraryError::NameTaken) => {}
                Err(e) => panic!("{e}"),
            }
        }
        let page = store.list(&alice, &all()).await.unwrap();
        assert_eq!((kept, page.held, page.total), (4, 4, 4));
        let mut names: Vec<_> = page.items.iter().map(|i| i.name.clone()).collect();
        names.dedup();
        assert_eq!(names.len(), 4);
    })
    .await;
}

/// A change swaps the revision the caller read, keeps the name, and a second one from the same reading is refused.
pub async fn a_change_needs_the_revision_that_was_read<S: SkillLibrary>(store: S) {
    within(async {
        let (alice, skill) = (person(), id());
        let first = store
            .insert(&alice, &skill, &draft("notes", "one"), ROOM, t0())
            .await
            .unwrap();
        let mut next = draft("renamed", "two");
        next.source = SkillSource::Written;
        next.skill.files = BTreeMap::new();
        let later = t0() + SignedDuration::from_secs(5);
        let second = store
            .replace(&alice, &skill, &next, first.revision, ROOM, later)
            .await
            .unwrap();
        assert!(second.revision > first.revision);
        assert_eq!(second.draft.skill.name, "notes");
        assert_eq!(second.draft.skill.text, "two");
        assert_eq!(second.draft.title, "The renamed");
        assert_eq!(second.draft.source, SkillSource::Written);
        assert_eq!(second.updated_at, later);
        assert_eq!(
            store.get(&alice, &skill).await.unwrap(),
            Some(second.clone())
        );
        let late = store
            .replace(&alice, &skill, &next, first.revision, ROOM, later)
            .await;
        assert!(matches!(late, Err(SkillLibraryError::Changed)));
        let late = store.delete(&alice, &skill, Some(first.revision)).await;
        assert!(matches!(late, Err(SkillLibraryError::Changed)));
        store
            .delete(&alice, &skill, Some(second.revision))
            .await
            .unwrap();
        assert_eq!(store.get(&alice, &skill).await.unwrap(), None);
        let gone = store.delete(&alice, &skill, None).await;
        assert!(matches!(gone, Err(SkillLibraryError::NotFound)));
        let gone = store
            .replace(&alice, &skill, &next, SkillRevision(1), ROOM, later)
            .await;
        assert!(matches!(gone, Err(SkillLibraryError::NotFound)));
    })
    .await;
}

/// A page is ordered by title, filtered by the text with its signs taken as they are, and says what the person holds.
pub async fn a_page_is_ordered_filtered_and_counted<S: SkillLibrary>(store: S) {
    within(async {
        let alice = person();
        let mut weight = 0;
        for name in ["b", "a", "c"] {
            let mut d = draft(name, "x");
            if name == "a" {
                d.title = "the 100%_a".to_owned();
            }
            weight += d.skill.size_bytes();
            store.insert(&alice, &id(), &d, ROOM, t0()).await.unwrap();
        }
        let names = |page: &crate::LibraryPage| -> Vec<String> {
            page.items.iter().map(|i| i.name.clone()).collect()
        };
        let page = store.list(&alice, &all()).await.unwrap();
        assert_eq!(names(&page), ["a", "b", "c"]);
        assert_eq!((page.total, page.held, page.held_bytes), (3, 3, weight));
        assert_eq!(page.items[1].files, 1);
        assert_eq!(page.items[1].source, draft("b", "x").source);
        assert_eq!(page.items[1].bytes, draft("b", "x").skill.size_bytes());
        let query = |text: &str, limit, offset| LibraryQuery {
            text: Some(text.to_owned()),
            limit,
            offset,
        };
        let page = store.list(&alice, &query("%_A", 100, 0)).await.unwrap();
        assert_eq!(
            (names(&page), page.total, page.held),
            (vec!["a".to_owned()], 1, 3)
        );
        let page = store.list(&alice, &query(" WHEN ", 1, 1)).await.unwrap();
        assert_eq!((names(&page), page.total), (vec!["b".to_owned()], 3));
        let page = store.list(&alice, &query("", 0, 0)).await.unwrap();
        assert_eq!(page.items.len(), 1);
    })
    .await;
}

/// Erasing a person deletes their skills only, and is idempotent.
pub async fn erase_person_removes_the_skills_of_that_person_only<S: SkillLibrary>(store: S) {
    within(async {
        let (alice, bob) = (person(), person());
        for (who, name) in [(&alice, "a"), (&alice, "b"), (&bob, "a")] {
            store
                .insert(who, &id(), &draft(name, "x"), ROOM, t0())
                .await
                .unwrap();
        }
        assert_eq!(store.erase_person(&alice).await.unwrap(), 2);
        assert_eq!(store.erase_person(&alice).await.unwrap(), 0);
        assert_eq!(store.list(&alice, &all()).await.unwrap().held, 0);
        assert_eq!(store.list(&bob, &all()).await.unwrap().held, 1);
    })
    .await;
}

/// Nothing a library prints holds a word of a skill.
pub async fn nothing_printed_holds_a_word_of_a_skill<S: SkillLibrary>(store: S) {
    within(async {
        let (alice, skill) = (person(), id());
        let mut d = draft("notes", SENTINEL);
        d.skill.description = SENTINEL.to_owned();
        d.title = SENTINEL.to_owned();
        store.insert(&alice, &skill, &d, ROOM, t0()).await.unwrap();
        let again = store.insert(&alice, &skill, &d, ROOM, t0()).await;
        let named = store.insert(&alice, &id(), &d, ROOM, t0()).await;
        let page = store.list(&alice, &all()).await.unwrap();
        let printed = format!("{again:?} {named:?} {page:?}");
        assert!(!printed.contains(SENTINEL), "{printed}");
        assert!(!printed.contains(alice.as_str()));
    })
    .await;
}
