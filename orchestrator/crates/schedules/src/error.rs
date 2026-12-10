//! The error the schedule logic answers with.

use orch_core::{AgentId, Classify, ErrorClass, ScheduleRefusal};
use orch_ports::{AgentError, RegistryError, ScheduleStoreError, StoreError};

/// Why a request about schedules failed. The application maps each to its own error and keeps the
/// class.
#[derive(Debug, thiserror::Error)]
pub enum ScheduleError {
    /// A rule of the schedule refuses the request (a cron expression, a zone, an `at` in the past,
    /// the prompt, an agent the person may not use).
    #[error(transparent)]
    Refused(#[from] ScheduleRefusal),
    /// The person holds as many schedules as they may.
    #[error("a person holds at most {limit} schedules")]
    TooMany {
        /// The limit.
        limit: usize,
    },
    /// No such schedule for this person.
    #[error("not found")]
    NotFound,
    /// The store failed.
    #[error(transparent)]
    Store(StoreError),
    /// The agent registry could not be read.
    #[error("the agent registry is unreachable")]
    Registry {
        /// What the registry said.
        #[source]
        source: RegistryError,
    },
    /// An agent failed.
    #[error("agent {agent} is unavailable")]
    Upstream {
        /// The agent.
        agent: AgentId,
        /// What it said.
        #[source]
        source: AgentError,
    },
    /// Something that should not happen.
    #[error("internal error: {0}")]
    Internal(String),
}

impl ScheduleError {
    /// An agent failed.
    pub fn upstream(agent: &AgentId, source: AgentError) -> Self {
        ScheduleError::Upstream {
            agent: agent.clone(),
            source,
        }
    }
}

impl Classify for ScheduleError {
    /// The class the API answers by. Matched here, in the crate that defines the enum, so a variant
    /// added later fails to compile until it has a class.
    fn class(&self) -> ErrorClass {
        match self {
            ScheduleError::Refused(refusal) => refusal.class(),
            ScheduleError::TooMany { .. } => ErrorClass::Rejected,
            ScheduleError::NotFound => ErrorClass::NotFound,
            ScheduleError::Store(source) => source.class(),
            ScheduleError::Registry { source } => source.class(),
            ScheduleError::Upstream { source, .. } => source.class(),
            ScheduleError::Internal(_) => ErrorClass::Internal,
        }
    }
}

/// What a failed call to the schedule store is to the person.
pub fn schedule_store_error(e: ScheduleStoreError) -> ScheduleError {
    match e {
        ScheduleStoreError::TooMany { limit } => ScheduleError::TooMany { limit },
        ScheduleStoreError::Exists => {
            ScheduleError::Internal("a fresh schedule id was already taken".to_owned())
        }
        other => ScheduleError::Store(StoreError::internal(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_keeps_the_class_it_had_in_the_application() {
        let cases = [
            (
                ScheduleError::Refused(ScheduleRefusal::EmptyPrompt),
                ErrorClass::Invalid,
            ),
            (ScheduleError::TooMany { limit: 50 }, ErrorClass::Rejected),
            (ScheduleError::NotFound, ErrorClass::NotFound),
            (
                ScheduleError::Internal("x".to_owned()),
                ErrorClass::Internal,
            ),
        ];
        for (error, class) in cases {
            assert_eq!(error.class(), class, "{error}");
        }
    }

    #[test]
    fn a_store_that_refuses_the_limit_is_too_many() {
        let e = schedule_store_error(ScheduleStoreError::TooMany { limit: 7 });
        assert!(matches!(e, ScheduleError::TooMany { limit: 7 }));
    }
}
