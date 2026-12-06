//! The restart-recovery path runs in a small stack (a debug build, one thread).
//!
//! A worker of the production runtime has tokio's default stack of 2 MiB. In a debug build every
//! `.await` of a large future gets a stack slot of its own in the poll frame, so the frames of
//! `process` -> `delegate` -> `follow_task` -> `poll_task` -> `apply_snapshot` -> `apply_envelope`
//! -> `App::apply` add up. They once reached 1.6 MiB, and a change that added one more slot made the
//! orchestrator abort with "thread 'tokio-rt-worker' has overflowed its stack" on a restart.
//!
//! These tests run the recovery of a task on a thread with a deliberately small stack and a
//! current-thread runtime, so the dispatcher, the application and the scripted store all run on it.
//! A frame that grows past the budget fails here (the process aborts on the overflow) and not in
//! production. Keep a change that makes the path deeper under `STACK_BYTES`; do not raise it. Split
//! the future instead (`Box::pin` the large inner await: see `Dispatcher::follow_task`).
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use std::time::Duration;

use orch_core::ThreadState;
use support::*;

/// A thread with half of tokio's default worker stack: the recovery path has to fit with headroom.
const STACK_BYTES: usize = 1024 * 1024;

const FIVE: [&str; 5] = [
    "user_message",
    "agent_status:working",
    "artifact",
    "agent_status:completed",
    "thread_state:done",
];

/// Runs `body` on a thread of `STACK_BYTES`; an overflow aborts the process, a panic fails the test.
fn on_small_stack<F, Fut>(body: F)
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: std::future::Future<Output = ()>,
{
    let thread = std::thread::Builder::new()
        .name("small-stack".to_owned())
        .stack_size(STACK_BYTES)
        .spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(body());
        })
        .unwrap();
    thread.join().expect("the small-stack thread panicked");
}

/// The first instance dies mid-stream; a second one takes the task over (by resubscribing, or by
/// polling when the agent cannot resubscribe).
async fn recovery(resubscribe: bool) {
    let w = World::new();
    w.agent.set_resubscribe_supported(resubscribe);
    let app1 = w.app();
    let run1 = spawn_dispatcher(&app1, fast(), "instance-1");
    let t = create(&app1, &alice(), "plain", "gate crash").await;
    wait_state(&app1, &alice(), t.id, ThreadState::Working).await;
    run1.kill();

    let app2 = w.app();
    let run2 = spawn_dispatcher(&app2, fast(), "instance-2");
    tokio::time::sleep(Duration::from_millis(600)).await;
    w.agent.release_gate();
    wait_state(&app2, &alice(), t.id, ThreadState::Done).await;
    assert_eq!(shape(&events(&app2, &alice(), t.id).await), FIVE);
    assert_eq!(w.agent.sends().len(), 1);
    run2.shutdown().await;
}

#[test]
fn recovery_by_polling_fits_in_a_small_stack() {
    on_small_stack(|| recovery(false));
}

#[test]
fn recovery_by_resubscribing_fits_in_a_small_stack() {
    on_small_stack(|| recovery(true));
}

/// The same path without a restart: the agent drops the stream and the dispatcher takes over by
/// polling (`follow_task` -> `poll_task`).
#[test]
fn a_dropped_stream_taken_over_by_polling_fits_in_a_small_stack() {
    on_small_stack(|| async {
        let w = World::new();
        w.agent.set_resubscribe_supported(false);
        let app = w.app();
        let run = spawn_dispatcher(&app, fast(), "d1");
        let t = create(&app, &alice(), "plain", "drop connection").await;
        wait_state(&app, &alice(), t.id, ThreadState::Working).await;
        w.agent.release_gate();
        wait_state(&app, &alice(), t.id, ThreadState::Done).await;
        assert_eq!(shape(&events(&app, &alice(), t.id).await), FIVE);
        run.shutdown().await;
    });
}
