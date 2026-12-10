//! A person's schedules: the logic behind them (issue #414, `docs/api/schedules-v1.md`).
//!
//! A schedule sends the person's prompt to an agent, at the times they chose, in one thread of
//! theirs. The rules of a timetable are [`orch_core::schedule`]; where a schedule lives is the
//! [`ScheduleStore`](orch_ports::ScheduleStore) port. This crate holds what needs only those ports,
//! the clock and the id source: the request types, the checks on a timetable, and making, listing,
//! reading and deleting a schedule, including the schedules an agent keeps (`source: "agent"`).
//!
//! # Who may
//!
//! * **A schedule is its owner's alone.** Every method asks the store with the caller's id, so
//!   another person's schedule is [`ScheduleError::NotFound`], the answer for an id that never
//!   existed.
//! * **The application decides the rights**: `thread.write`, and `agent.invoke` over an agent the
//!   person may see (ADR 0045). It checks them before it calls [`ScheduleService::create`].
//!
//! # A schedule the agent keeps (`source: "agent"`)
//!
//! When the agent's live card lists `schedules/v1`, [`ScheduleService::create`] makes the schedule
//! **at the agent** and keeps a row of its own (the person's timetable, the agent's id for it, no
//! `next_due`). Listing and reading merge the agent's own `next` and `last_fired` into the row;
//! deleting calls the agent first and keeps the row when the agent cannot be asked.
//!
//! # What stays in the application
//!
//! Firing a schedule puts a message in a thread, which needs the dispatcher. So `fire_due_schedules`,
//! `fire_into_thread` and the import of an agent's firings stay in `orch-app`. They use
//! [`firing_thread`] and [`schedule_store_error`] from here.
//!
//! # How it is split from the application
//!
//! [`ScheduleService`] runs the logic over a [`ScheduleHost`], the narrow trait `orch-app`
//! implements for `App<P>`. Every answer is a [`ScheduleError`], which the application maps to its
//! own `AppError` without changing the class.

mod error;
mod firing;
mod host;
mod requests;
mod service;

pub use error::{ScheduleError, schedule_store_error};
pub use firing::firing_thread;
pub use host::ScheduleHost;
pub use requests::{NewSchedule, TimetableInput};
pub use service::ScheduleService;
