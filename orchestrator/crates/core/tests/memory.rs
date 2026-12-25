//! A person's memory in a thread (ADR 0091, slice M2): the switch is a decision of the transition in every state, a note
//! an agent wrote is said in the log with its id alone, and the switch follows the job.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use ThreadState::{Blocked, Cancelled, Done, Failed, Queued, Verifying, Working};
use orch_core::{
    Actor, AgentId, Command, EventBody, EventDraft, Input, Job, MemoryNotedData,
    MemorySwitchedData, NoteChange, Snapshot, ThreadState, UserId, transition,
};

const EVERY_STATE: [ThreadState; 7] =
    [Queued, Working, Verifying, Blocked, Done, Failed, Cancelled];

fn person() -> Actor {
    Actor::user(&UserId::new("me@example.com"))
}

fn thread(state: ThreadState, memory: bool) -> Snapshot {
    Snapshot {
        state,
        job: Job {
            memory,
            ..Job::default()
        },
    }
}

fn switch(on: bool) -> Input {
    Input::SetMemory {
        actor: person(),
        on,
    }
}

#[test]
fn the_switch_is_one_event_in_every_state_and_moves_nothing_else() {
    for state in EVERY_STATE {
        for on in [true, false] {
            let (next, cmds) = transition(&thread(state, !on), &switch(on)).unwrap();
            assert_eq!(next, thread(state, on), "{state:?}");
            assert_eq!(
                cmds,
                vec![Command::Append(EventDraft {
                    actor: person(),
                    body: EventBody::MemorySwitched(MemorySwitchedData { on }),
                })],
                "{state:?}"
            );
            // the same value is said by nothing
            let (same, none) = transition(&next, &switch(on)).unwrap();
            assert_eq!((same, none), (next, vec![]), "{state:?}");
        }
    }
}

#[test]
fn a_note_is_said_in_the_log_and_the_thread_is_as_it_was() {
    let data = MemoryNotedData {
        note: "m-7f3a1c2e9b4d".to_owned(),
        change: NoteChange::Saved,
    };
    let actor = Actor::agent(&AgentId::new("coder"), None);
    for state in EVERY_STATE {
        let before = thread(state, true);
        let input = Input::MemoryNoted {
            actor: actor.clone(),
            data: data.clone(),
        };
        let (next, cmds) = transition(&before, &input).unwrap();
        assert_eq!(next, before, "{state:?}");
        assert_eq!(cmds.len(), 1, "{state:?}");
    }
    let wire = serde_json::to_value(EventBody::MemoryNoted(data)).unwrap();
    assert!(wire.to_string().contains("m-7f3a1c2e9b4d"));
    assert!(wire.to_string().contains("saved"));
}

#[test]
fn a_new_job_keeps_the_switch() {
    let job = thread(Done, true).job;
    assert!(job.next().memory);
}
