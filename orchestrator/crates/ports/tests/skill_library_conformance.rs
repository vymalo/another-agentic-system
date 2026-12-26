//! Runs the `SkillLibrary` conformance testkit against the in-memory adapter, and looks at what only it has.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use orch_core::UserId;
use orch_ports::memory::MemorySkillLibrary;
use orch_ports::{LibraryQuery, SkillLibrary};

async fn make() -> Option<MemorySkillLibrary> {
    Some(MemorySkillLibrary::new())
}

orch_ports::skill_library_conformance!(make);

/// A taken-down library answers with an error, never with "no skills".
#[tokio::test]
async fn a_taken_down_library_never_says_that_there_are_no_skills() {
    let store = MemorySkillLibrary::new();
    let alice = UserId::new("alice@example.test");
    store.set_down(true);
    assert!(store.list(&alice, &LibraryQuery::default()).await.is_err());
    store.set_down(false);
    assert!(store.list(&alice, &LibraryQuery::default()).await.is_ok());
}
