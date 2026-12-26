//! A person's memory, slices M1 and M2 (ADR 0091): off unless the deployment writes the section; on, a person writes, lists,
//! edits and deletes their own notes and says which agents may read and write them; another person's note is never
//! found; the bounds are the contract's; erasing an account removes the person's notes and grants and nobody else's.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orch_app::{
    AccountEraseSettings, AgentScope, AppConfig, AppError, Creation, ForkAt, ForkRequest, Inbound,
    MAX_MEMORY_AGENTS, MemoryRefusal, NewThread, NoteAnswer, NoteCall, NoteFailure, Permission,
    PersonMemorySettings, Policy, RoleGrant,
};
use orch_core::{
    AgentId, ChildOf, Classify, ErrorClass, EventBody, ForgetInput, Grant, Learning,
    MAX_NOTE_BYTES, MAX_NOTES, MemoryError, MemorySettings, MemorySwitchedData, MemoryTool, Note,
    ReadInput, ReadResult, Refusal, SaveInput, ThreadId, ThreadRecord, ThreadState, Timestamp,
    UserId,
};
use orch_ports::{MemoryErased, MemoryNoteStore, MemoryNoteStoreError, Principal, Role};
use support::*;

fn policy() -> Policy {
    Policy::new(
        BTreeMap::from([(
            Role::new("member"),
            RoleGrant {
                max_network_tier: None,
                permissions: BTreeSet::from([
                    Permission::AgentRead,
                    Permission::AgentInvoke,
                    Permission::ThreadRead,
                    Permission::ThreadWrite,
                    Permission::AccountDelete,
                ]),
                agents: AgentScope::All,
                max_tier: None,
                models: None,
            },
        )]),
        Some(Role::new("member")),
    )
    .unwrap()
}

fn person(email: &str) -> Principal {
    Principal {
        roles: [Role::new("member")].into(),
        ..Principal::of(UserId::new(email))
    }
}

fn app(w: &World, on: bool) -> Arc<TestApp> {
    w.app_with(AppConfig {
        policy: policy(),
        memory: on.then(|| PersonMemorySettings::new(w.store.clone())),
        account_erase: Some(
            AccountEraseSettings::new(
                90,
                "Delete it at the identity provider.",
                b"memory-test-pseudonym-key-0123456789abcdef-xx",
            )
            .unwrap(),
        ),
        ..AppConfig::default()
    })
}

fn refused(err: AppError, expected: MemoryRefusal) {
    assert!(
        matches!(&err, AppError::Memory(got) if *got == expected),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_deployment_with_no_memory_says_so_and_keeps_nothing() {
    let w = World::new();
    let off = app(&w, false);
    let ana = person("ana@example.test");
    assert!(!off.memory_on());
    let disabled = off.create_my_memory(&ana, "I use Helm").await.unwrap_err();
    assert_eq!(disabled.class(), ErrorClass::NotFound);
    refused(disabled, MemoryRefusal::Disabled);
    refused(
        off.list_my_memories(&ana, None, 0).await.unwrap_err(),
        MemoryRefusal::Disabled,
    );
    refused(
        off.edit_my_memory(&ana, "m-1", "x").await.unwrap_err(),
        MemoryRefusal::Disabled,
    );
    refused(
        off.delete_my_memory(&ana, "m-1").await.unwrap_err(),
        MemoryRefusal::Disabled,
    );
    refused(
        off.my_memory_settings(&ana).await.unwrap_err(),
        MemoryRefusal::Disabled,
    );
    refused(
        off.set_my_memory_grant(&ana, "coder", true, true)
            .await
            .unwrap_err(),
        MemoryRefusal::Disabled,
    );
    // nothing reached the store
    let owner = UserId::new("ana@example.test");
    assert!(w.store.list_notes(&owner).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_person_writes_lists_edits_and_deletes_their_own_notes() {
    let w = World::new();
    let on = app(&w, true);
    let ana = person("ana@example.test");
    let first = on
        .create_my_memory(&ana, "  I deploy with Helm \n")
        .await
        .unwrap();
    assert_eq!(first.text, "I deploy with Helm");
    assert_eq!(first.written_by, "person");
    assert!(
        first.id.starts_with("m-") && first.id.len() == 14,
        "{}",
        first.id
    );
    let second = on
        .create_my_memory(&ana, "staging is kestrel")
        .await
        .unwrap();
    assert_ne!(first.id, second.id);

    let page = on.list_my_memories(&ana, None, 0).await.unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(
        page.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        [second.id.as_str(), first.id.as_str()],
        "newest first"
    );
    assert_eq!(page.next_offset, None);

    // paged
    let one = on.list_my_memories(&ana, Some(1), 0).await.unwrap();
    assert_eq!(
        (one.notes.len(), one.total, one.next_offset),
        (1, 2, Some(1))
    );
    let last = on.list_my_memories(&ana, Some(1), 1).await.unwrap();
    assert_eq!(last.notes[0].id, first.id);
    assert_eq!(last.next_offset, None);
    assert!(
        on.list_my_memories(&ana, Some(1), 9)
            .await
            .unwrap()
            .notes
            .is_empty()
    );

    // an edit keeps the id, the place and the time, and the words are the person's now
    let edited = on
        .edit_my_memory(&ana, &first.id, "I deploy with Kustomize")
        .await
        .unwrap();
    assert_eq!(edited.id, first.id);
    assert_eq!(edited.saved_at, first.saved_at);
    assert_eq!(edited.text, "I deploy with Kustomize");
    let page = on.list_my_memories(&ana, None, 0).await.unwrap();
    assert_eq!(page.notes[1], edited);

    // a delete is idempotent
    on.delete_my_memory(&ana, &first.id).await.unwrap();
    on.delete_my_memory(&ana, &first.id).await.unwrap();
    assert_eq!(on.list_my_memories(&ana, None, 0).await.unwrap().total, 1);
    assert!(matches!(
        on.edit_my_memory(&ana, &first.id, "back")
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
}

#[tokio::test]
async fn another_persons_note_is_not_found_not_edited_and_not_deleted() {
    let w = World::new();
    let on = app(&w, true);
    let (ana, ben) = (person("ana@example.test"), person("ben@example.test"));
    let secret = on.create_my_memory(&ana, "a secret of ana").await.unwrap();

    assert!(
        on.list_my_memories(&ben, None, 0)
            .await
            .unwrap()
            .notes
            .is_empty()
    );
    // an edit of ana's id is the 404 of an id that never existed
    let theirs = on
        .edit_my_memory(&ben, &secret.id, "ben was here")
        .await
        .unwrap_err();
    let nobodys = on
        .edit_my_memory(&ben, "m-000000000000", "ben was here")
        .await
        .unwrap_err();
    assert!(matches!(theirs, AppError::NotFound), "{theirs:?}");
    assert!(matches!(nobodys, AppError::NotFound), "{nobodys:?}");
    // a delete is the success of an id that never existed, and removes nothing of ana's
    on.delete_my_memory(&ben, &secret.id).await.unwrap();
    let kept = on.list_my_memories(&ana, None, 0).await.unwrap();
    assert_eq!(kept.notes, vec![secret.clone()]);

    // ana's grants are not ben's
    on.set_my_memory_grant(&ana, "coder", true, false)
        .await
        .unwrap();
    assert!(on.my_memory_settings(&ben).await.unwrap().agents.is_empty());
}

#[tokio::test]
async fn the_words_of_a_note_are_bounded_and_refused_in_fixed_words() {
    let w = World::new();
    let on = app(&w, true);
    let ana = person("ana@example.test");
    for empty in ["", "  \n\t ", "a\0b"] {
        refused(
            on.create_my_memory(&ana, empty).await.unwrap_err(),
            MemoryRefusal::Invalid,
        );
    }
    let long = "z".repeat(MAX_NOTE_BYTES + 1);
    let err = on.create_my_memory(&ana, &long).await.unwrap_err();
    assert_eq!(err.class(), ErrorClass::Invalid);
    assert!(!err.to_string().contains("zzz"), "the error names the text");
    refused(err, MemoryRefusal::TooLong);
    assert!(
        on.create_my_memory(&ana, &"z".repeat(MAX_NOTE_BYTES))
            .await
            .is_ok()
    );
    // an edit has the same bounds, and a refused edit changes nothing
    let note = on.create_my_memory(&ana, "keep me").await.unwrap();
    refused(
        on.edit_my_memory(&ana, &note.id, " ").await.unwrap_err(),
        MemoryRefusal::Invalid,
    );
    refused(
        on.edit_my_memory(&ana, &note.id, &long).await.unwrap_err(),
        MemoryRefusal::TooLong,
    );
    let page = on.list_my_memories(&ana, None, 0).await.unwrap();
    assert!(page.notes.iter().any(|n| n.text == "keep me"));
    // an id that cannot be ours is answered without the store
    assert!(matches!(
        on.edit_my_memory(&ana, &"m".repeat(65), "x")
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
    on.delete_my_memory(&ana, "a\0b").await.unwrap();
}

#[tokio::test]
async fn a_person_holds_at_most_two_hundred_notes_and_nothing_is_evicted() {
    let w = World::new();
    let on = app(&w, true);
    let ana = person("ana@example.test");
    for i in 0..MAX_NOTES {
        on.create_my_memory(&ana, &format!("note {i}"))
            .await
            .unwrap();
    }
    let err = on.create_my_memory(&ana, "one too many").await.unwrap_err();
    assert_eq!(err.class(), ErrorClass::Rejected);
    refused(err, MemoryRefusal::TooMany);
    let page = on.list_my_memories(&ana, Some(100), 0).await.unwrap();
    assert_eq!(page.total, MAX_NOTES);
    assert_eq!(
        page.notes[0].text,
        format!("note {}", MAX_NOTES - 1),
        "the newest is kept"
    );
    // a delete makes room, and an edit never needed it
    on.delete_my_memory(&ana, &page.notes[0].id).await.unwrap();
    assert!(on.create_my_memory(&ana, "room again").await.is_ok());
}

#[tokio::test]
async fn memory_is_off_for_every_agent_until_the_person_turns_it_on() {
    let w = World::new();
    let on = app(&w, true);
    let ana = person("ana@example.test");
    let fresh = on.my_memory_settings(&ana).await.unwrap();
    assert_eq!(
        fresh.default,
        Grant {
            read: false,
            write: false
        }
    );
    assert!(fresh.agents.is_empty());
    assert_eq!(fresh.grant("coder"), None);

    let set = on
        .set_my_memory_grant(&ana, "coder", true, true)
        .await
        .unwrap();
    assert_eq!(
        set.grant("coder"),
        Some(Grant {
            read: true,
            write: true
        })
    );
    // one agent's grant leaves the others off, and a read-only grant is asymmetric on purpose
    let set = on
        .set_my_memory_grant(&ana, "researcher", true, false)
        .await
        .unwrap();
    assert_eq!(
        set.grant("researcher"),
        Some(Grant {
            read: true,
            write: false
        })
    );
    assert_eq!(
        set.grant("coder"),
        Some(Grant {
            read: true,
            write: true
        })
    );
    assert_eq!(set.default, Grant::default());
    // turning it back off is the same call
    let set = on
        .set_my_memory_grant(&ana, "coder", false, false)
        .await
        .unwrap();
    assert_eq!(set.grant("coder"), Some(Grant::default()));
    // an agent id is bounded
    for bad in ["", "a\nb", &"a".repeat(129)] {
        assert!(matches!(
            on.set_my_memory_grant(&ana, bad, true, true)
                .await
                .unwrap_err(),
            AppError::Invalid(_)
        ));
    }
    assert_eq!(on.my_memory_settings(&ana).await.unwrap().agents.len(), 2);
}

#[tokio::test]
async fn a_person_holds_grants_for_at_most_a_hundred_agents() {
    let w = World::new();
    let on = app(&w, true);
    let ana = person("ana@example.test");
    for i in 0..MAX_MEMORY_AGENTS {
        on.set_my_memory_grant(&ana, &format!("agent-{i}"), true, false)
            .await
            .unwrap();
    }
    refused(
        on.set_my_memory_grant(&ana, "one-more", true, false)
            .await
            .unwrap_err(),
        MemoryRefusal::TooManyAgents,
    );
    // an agent already held can still be changed
    let set = on
        .set_my_memory_grant(&ana, "agent-0", false, false)
        .await
        .unwrap();
    assert_eq!(set.grant("agent-0"), Some(Grant::default()));
}

/// A store that cannot be reached.
struct Down;

fn down<T>() -> Result<T, MemoryNoteStoreError> {
    Err(MemoryNoteStoreError::unavailable("down"))
}

impl MemoryNoteStore for Down {
    async fn save_note(
        &self,
        _: &UserId,
        _: &SaveInput,
        _: &str,
        _: Option<orch_core::ThreadId>,
        _: &str,
        _: Timestamp,
    ) -> Result<Note, MemoryNoteStoreError> {
        down()
    }
    async fn read_notes(
        &self,
        _: &UserId,
        _: &ReadInput,
    ) -> Result<ReadResult, MemoryNoteStoreError> {
        down()
    }
    async fn edit_note(
        &self,
        _: &UserId,
        _: &ForgetInput,
        _: &SaveInput,
    ) -> Result<Option<Note>, MemoryNoteStoreError> {
        down()
    }
    async fn list_notes(&self, _: &UserId) -> Result<Vec<Note>, MemoryNoteStoreError> {
        down()
    }
    async fn forget_note(&self, _: &UserId, _: &ForgetInput) -> Result<bool, MemoryNoteStoreError> {
        down()
    }
    async fn memory_settings(&self, _: &UserId) -> Result<MemorySettings, MemoryNoteStoreError> {
        down()
    }
    async fn set_memory_grant(
        &self,
        _: &UserId,
        _: &str,
        _: Grant,
    ) -> Result<(), MemoryNoteStoreError> {
        down()
    }
    async fn memory_learning(&self, _: &UserId) -> Result<Learning, MemoryNoteStoreError> {
        down()
    }
    async fn set_memory_learning(
        &self,
        _: &UserId,
        _: Learning,
    ) -> Result<(), MemoryNoteStoreError> {
        down()
    }
    async fn delete_all_for(&self, _: &UserId) -> Result<MemoryErased, MemoryNoteStoreError> {
        down()
    }
}

#[tokio::test]
async fn a_store_that_is_down_is_a_transient_refusal_with_no_words_in_it() {
    let w = World::new();
    let on = w.app_with(AppConfig {
        policy: policy(),
        memory: Some(PersonMemorySettings::new(Down)),
        ..AppConfig::default()
    });
    let ana = person("ana@example.test");
    let errors = [
        on.create_my_memory(&ana, "words that must not come back")
            .await
            .unwrap_err(),
        on.list_my_memories(&ana, None, 0).await.unwrap_err(),
        on.edit_my_memory(&ana, "m-1", "words that must not come back")
            .await
            .unwrap_err(),
        on.delete_my_memory(&ana, "m-1").await.unwrap_err(),
        on.my_memory_settings(&ana).await.unwrap_err(),
        on.set_my_memory_grant(&ana, "coder", true, true)
            .await
            .unwrap_err(),
    ];
    for err in errors {
        assert_eq!(err.class(), ErrorClass::Transient, "{err:?}");
        assert!(!err.to_string().contains("words"), "{err}");
        refused(err, MemoryRefusal::Unavailable);
    }
}

#[tokio::test]
async fn erasing_an_account_removes_the_notes_and_grants_of_that_person_alone() {
    let w = World::new();
    let on = app(&w, true);
    let (ana, ben) = (person("ana@example.test"), person("ben@example.test"));
    // ana has nothing but memory: the erase is not "nothing to erase"
    on.create_my_memory(&ana, "one").await.unwrap();
    on.create_my_memory(&ana, "two").await.unwrap();
    on.set_my_memory_grant(&ana, "coder", true, true)
        .await
        .unwrap();
    let kept = on.create_my_memory(&ben, "ben keeps this").await.unwrap();
    on.set_my_memory_grant(&ben, "coder", true, false)
        .await
        .unwrap();

    on.erase_account(&ana, "ana@example.test", "ana@example.test")
        .await
        .unwrap();
    let owner = UserId::new("ana@example.test");
    assert!(w.store.list_notes(&owner).await.unwrap().is_empty());
    assert!(
        w.store
            .memory_settings(&owner)
            .await
            .unwrap()
            .agents
            .is_empty()
    );
    // ben is untouched
    assert_eq!(
        on.list_my_memories(&ben, None, 0).await.unwrap().notes,
        vec![kept]
    );
    assert_eq!(
        on.my_memory_settings(&ben).await.unwrap().grant("coder"),
        Some(Grant {
            read: true,
            write: false
        })
    );
    // the second call finds nothing
    assert!(matches!(
        on.erase_account(&ana, "ana@example.test", "ana@example.test")
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
}

#[tokio::test]
async fn a_deployment_without_memory_erases_an_account_as_before() {
    let w = World::new();
    let off = app(&w, false);
    let ana = person("ana@example.test");
    // nothing at all to erase: the answer of a second call
    assert!(matches!(
        off.erase_account(&ana, "ana@example.test", "ana@example.test")
            .await
            .unwrap_err(),
        AppError::NotFound
    ));
}

// ---- slice M2: the thread's switch, and what an agent may do ----

/// The switches the log of `thread` says, in order.
async fn switches(app: &TestApp, who: &UserId, thread: ThreadId) -> Vec<bool> {
    events(app, who, thread)
        .await
        .into_iter()
        .filter_map(|event| match event.body {
            EventBody::MemorySwitched(MemorySwitchedData { on }) => Some(on),
            _ => None,
        })
        .collect()
}

fn copy_after(seq: i64, agent: Option<&str>) -> ForkRequest {
    ForkRequest {
        at: ForkAt::AfterTurn { seq, first: None },
        target: agent.map(target),
        id: None,
    }
}

fn read() -> NoteCall {
    NoteCall::Read(ReadInput {
        query: None,
        limit: 50,
    })
}

async fn may_read(app: &TestApp, thread: &ThreadRecord, main: bool) -> Result<(), Refusal> {
    app.agent_memory(thread, &AgentId::new("plain"), main)
        .await
        .unwrap()
        .check(MemoryTool::Read)
}

#[tokio::test]
async fn a_new_thread_starts_on_for_an_agent_the_person_allowed_and_only_for_it() {
    let w = World::new();
    let app = app(&w, true);
    let ana = UserId::new("ana@example.test");
    let before = create(&app, &ana, "plain", "echo hi").await;
    assert!(!before.job.memory);

    // reading alone, or writing alone, is enough
    for (read, write) in [(true, false), (false, true)] {
        app.set_my_memory_grant(&ana, "plain", read, write)
            .await
            .unwrap();
        let thread = create(&app, &ana, "plain", "echo hi").await;
        assert!(thread.job.memory);
        assert_eq!(switches(&app, &ana, thread.id).await, [true]);
    }
    assert!(!create(&app, &ana, "coder", "echo hi").await.job.memory);
    let ben = UserId::new("ben@example.test");
    assert!(!create(&app, &ben, "plain", "echo hi").await.job.memory);
    // a thread that exists keeps its switch
    let kept = app.get_thread(&ana, before.id).await.unwrap();
    assert!(!kept.job.memory);

    let (main, made) = app
        .open_main_thread(&ana, &AgentId::new("plain"))
        .await
        .unwrap();
    assert!(made && main.job.memory);
    // and the grant taken back is off for the next one
    app.set_my_memory_grant(&ana, "plain", false, false)
        .await
        .unwrap();
    assert!(!create(&app, &ana, "plain", "echo hi").await.job.memory);
}

#[tokio::test]
async fn the_owner_alone_switches_a_thread_and_the_same_value_says_nothing() {
    let w = World::new();
    let app = app(&w, true);
    let ana = UserId::new("ana@example.test");
    let thread = create(&app, &ana, "plain", "echo hi").await;
    for (on, log) in [
        (true, vec![true]),
        (true, vec![true]),
        (false, vec![true, false]),
    ] {
        let after = app.set_thread_memory(&ana, thread.id, on).await.unwrap();
        assert_eq!(after.job.memory, on);
        assert_eq!(switches(&app, &ana, thread.id).await, log);
    }
    let other = app
        .set_thread_memory(&person("ben@example.test"), thread.id, true)
        .await
        .unwrap_err();
    assert!(matches!(other, AppError::NotFound), "{other:?}");
}

#[tokio::test]
async fn a_deployment_without_memory_has_no_switch() {
    let w = World::new();
    let app = app(&w, false);
    let ana = UserId::new("ana@example.test");
    let thread = create(&app, &ana, "plain", "echo hi").await;
    assert!(!thread.job.memory);
    let off = app
        .set_thread_memory(&ana, thread.id, true)
        .await
        .unwrap_err();
    refused(off, MemoryRefusal::Disabled);
}

#[tokio::test]
async fn a_temporary_thread_never_has_memory() {
    let w = World::new();
    let app = app(&w, true);
    let ana = UserId::new("ana@example.test");
    app.set_my_memory_grant(&ana, "plain", true, true)
        .await
        .unwrap();
    let created = app
        .create_thread_as(
            &ana,
            ThreadId(uuid::Uuid::now_v7()),
            NewThread {
                title: None,
                target: target("plain"),
                text: "echo hi".into(),
            },
            Inbound {
                temporary: true,
                ..Inbound::default()
            },
        )
        .await
        .unwrap();
    let Creation::Created { thread, .. } = created else {
        panic!("the thread was not created");
    };
    assert!(!thread.job.memory);
    let on = app
        .set_thread_memory(&ana, thread.id, true)
        .await
        .unwrap_err();
    assert!(matches!(on, AppError::Unprocessable(_)), "{on:?}");
    // off always works
    app.set_thread_memory(&ana, thread.id, false).await.unwrap();
}

#[tokio::test]
async fn both_the_grant_and_the_switch_allow_a_call_and_some_threads_never_do() {
    let w = World::new();
    let app = app(&w, true);
    let ana = UserId::new("ana@example.test");
    app.create_my_memory(&ana, "I use Helm").await.unwrap();
    app.set_my_memory_grant(&ana, "plain", true, false)
        .await
        .unwrap();
    let thread = create(&app, &ana, "plain", "echo hi").await;
    assert_eq!(may_read(&app, &thread, true).await, Ok(()));
    let off = Err(Refusal::Refused(MemoryError::MemoryOff));
    assert_eq!(
        may_read(&app, &thread, false).await,
        Err(Refusal::Refused(MemoryError::NotMainCaller))
    );

    let mut hooked = thread.clone();
    hooked.hook = Some(orch_core::HookOrigin {
        repository: "o/r".to_owned(),
        number: None,
        event: orch_core::HookEvent::Comment,
    });
    assert_eq!(may_read(&app, &hooked, true).await, off);
    let mut helper = thread.clone();
    helper.child_of = Some(ChildOf {
        thread: thread.id,
        session: "s1".to_owned(),
    });
    assert_eq!(may_read(&app, &helper, true).await, off);
    let mut temporary = thread.clone();
    temporary.temporary = true;
    assert_eq!(may_read(&app, &temporary, true).await, off);

    // the answer is the owner's notes, and a call the check refuses reaches no store
    let memory = app
        .agent_memory(&thread, &AgentId::new("plain"), true)
        .await
        .unwrap();
    let answer = app.note_call(&memory, &read(), None).await.unwrap();
    let NoteAnswer::Read(found) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(found.notes[0].text, "I use Helm");
    let save = NoteCall::Save(SaveInput("x".into()));
    let refused = app.note_call(&memory, &save, None).await.unwrap_err();
    assert!(
        matches!(
            refused,
            NoteFailure::Refused(Refusal::Refused(MemoryError::NoGrant))
        ),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_save_asked_twice_with_one_call_id_is_one_note() {
    let w = World::new();
    let app = app(&w, true);
    let ana = UserId::new("ana@example.test");
    app.set_my_memory_grant(&ana, "plain", true, true)
        .await
        .unwrap();
    let thread = create(&app, &ana, "plain", "echo hi").await;
    let memory = app
        .agent_memory(&thread, &AgentId::new("plain"), true)
        .await
        .unwrap();
    let save = NoteCall::Save(SaveInput("I use Helm".into()));
    let first = app.note_call(&memory, &save, Some("c1")).await.unwrap();
    let again = app.note_call(&memory, &save, Some("c1")).await.unwrap();
    assert_eq!(first, again);
    let other = app.note_call(&memory, &save, Some("c2")).await.unwrap();
    assert_ne!(first, other);
    let mine = app.list_my_memories(&ana, None, 0).await.unwrap();
    assert_eq!(mine.total, 2);
    let said = events(&app, &ana, thread.id)
        .await
        .into_iter()
        .filter(|event| matches!(event.body, EventBody::MemoryNoted(_)))
        .count();
    assert_eq!(said, 2);
}

#[tokio::test]
async fn a_fork_keeps_the_switch_with_the_same_agent_and_starts_anew_with_another() {
    let w = World::new();
    let app = app(&w, true);
    let ana = UserId::new("ana@example.test");
    let run = spawn_dispatcher(&app, fast(), "d1");
    app.set_my_memory_grant(&ana, "coder", true, true)
        .await
        .unwrap();
    let parent = create(&app, &ana, "plain", "echo hi").await;
    wait_state(&app, &ana, parent.id, ThreadState::Done).await;
    app.set_thread_memory(&ana, parent.id, true).await.unwrap();

    let same = app
        .fork_thread(&ana, parent.id, copy_after(1, None))
        .await
        .unwrap()
        .thread;
    assert!(same.job.memory, "the same conversation");
    app.set_thread_memory(&ana, parent.id, false).await.unwrap();
    let same = app
        .fork_thread(&ana, parent.id, copy_after(1, None))
        .await
        .unwrap()
        .thread;
    assert!(!same.job.memory, "the switch is the parent's as it is now");
    let other = app
        .fork_thread(&ana, parent.id, copy_after(1, Some("coder")))
        .await
        .unwrap()
        .thread;
    assert!(other.job.memory, "an agent the person allowed");
    drop(run);
}

/// A key that may write threads could ask an agent for the notes, so it neither turns memory on nor starts with it.
#[tokio::test]
async fn an_api_key_never_turns_memory_on() {
    let w = World::new();
    let app = app(&w, true);
    let ana = person("ana@example.test");
    app.set_my_memory_grant(&ana, "plain", true, true)
        .await
        .unwrap();
    let key = Principal {
        key_id: Some(orch_ports::ApiKeyId(uuid::Uuid::now_v7())),
        key_scopes: Some(
            ["thread.read", "thread.write", "agent.invoke"]
                .map(str::to_owned)
                .into(),
        ),
        ..ana.clone()
    };
    let thread = app
        .create_thread(
            &key,
            NewThread {
                title: None,
                target: target("plain"),
                text: "echo hi".into(),
            },
        )
        .await
        .unwrap();
    assert!(!thread.job.memory);
    let refused = app
        .set_thread_memory(&key, thread.id, true)
        .await
        .unwrap_err();
    assert_eq!(refused.class(), ErrorClass::Forbidden);
    // the person does, and a key does not turn it off either
    app.set_thread_memory(&ana, thread.id, true).await.unwrap();
    assert!(app.set_thread_memory(&key, thread.id, false).await.is_err());
}
