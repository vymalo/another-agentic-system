//! The thread of an agent's schedule.

use orch_core::{ScheduleId, ThreadId};

/// The id of the thread an agent's schedule tells its firings to: a function of the schedule's id,
/// so that replicas that find the first firing together make **one** thread.
pub fn firing_thread(id: &ScheduleId) -> ThreadId {
    let n = id.as_str().bytes().skip(2).fold(0u128, |n, b| {
        n * 36 + u128::from(char::from(b).to_digit(36).unwrap_or(0))
    });
    ThreadId(uuid::Uuid::from_u128(
        0x5c4e_d01e_0000_4000_8000_0000_0000_0000 | n,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thread_is_a_function_of_the_schedule() {
        let id = ScheduleId::from_entropy([7; 16]);
        assert_eq!(firing_thread(&id), firing_thread(&id));
        assert_ne!(
            firing_thread(&id),
            firing_thread(&ScheduleId::from_entropy([8; 16]))
        );
    }
}
