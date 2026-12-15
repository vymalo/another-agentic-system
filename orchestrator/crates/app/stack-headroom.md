# Stack headroom in the application

This page is part of the [`orch-app` README](README.md).

The dispatcher runs on tokio's workers, whose stack is 2 MiB. In a debug build, every `.await` of a large future takes a
stack slot of its own in the poll frame. So the frames of a long chain add up. The restart-recovery path (`process`,
`delegate`, `follow_task`, `poll_task`, `apply_snapshot`, `apply_envelope`, `App::apply`) once needed 1.6 MiB.

Each large async method of `Dispatcher` is a small shim that boxes its `*_body`. These are the row handlers, `follow_task`,
`poll_task`, `apply_envelope`, `apply_snapshot`, `finish` and `apply_quiet`. `App::apply` boxes `apply_fenced` and
`commit_loop`. So a caller holds a pointer-sized future, and the same path now needs about 0.4 MiB.

`tests/stack_headroom.rs` runs the recovery of a task on a thread of 1 MiB with a current-thread runtime. It covers recovery
by resubscribing, by polling, and after a restart. A change that makes the path deeper aborts there, not in production. Keep
a new large async method behind the same shim; do not raise the test's stack.
