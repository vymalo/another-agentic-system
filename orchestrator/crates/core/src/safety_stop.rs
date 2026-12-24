//! A run that a safety check of the agent's host stopped (`docs/api/safety-stops.md`): the agent says which check it
//! was as a code of a closed list, never in words. The person reads one plain line, and an operator finds out who.

use serde::{Deserialize, Serialize};

/// The safety check that stopped a run. A closed set: a word it does not hold is no safety stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyCheck {
    /// The sandbox of the run used a lot of CPU for a long time while no tool was at work, as a miner does.
    CpuGuard,
}

impl SafetyCheck {
    /// Every check, in the order of the counter.
    pub const ALL: [SafetyCheck; 1] = [SafetyCheck::CpuGuard];

    /// The word on the wire, in the store and in the label of the counter.
    pub const fn as_str(self) -> &'static str {
        match self {
            SafetyCheck::CpuGuard => "cpu_guard",
        }
    }

    /// The position in [`ALL`](Self::ALL).
    pub const fn index(self) -> usize {
        match self {
            SafetyCheck::CpuGuard => 0,
        }
    }

    /// The check a stored or sent word names.
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == word)
    }
}
