//! Readers of numbers and flags with their bounds.

use std::fmt;

use orch_core::AskLimits;

use super::defaults::{
    ASK_DEPTH_RANGE, ASK_PER_JOB_RANGE, ASK_RUNNING_RANGE, ASK_TIMEOUT_SECS_RANGE,
};
use super::error::ConfigError;

/// Parses an optional numeric variable with a default and a lower bound.
pub(super) fn number<T>(
    raw: Option<String>,
    var: &'static str,
    default: T,
    min: T,
) -> Result<T, ConfigError>
where
    T: std::str::FromStr + PartialOrd + fmt::Display + Copy,
    T::Err: fmt::Display,
{
    let Some(raw) = raw else { return Ok(default) };
    let value = raw.parse::<T>().map_err(|e| ConfigError::Invalid {
        var,
        reason: format!("{raw:?} is not a number ({e})"),
    })?;
    if value < min {
        return Err(ConfigError::Invalid {
            var,
            reason: format!("must be at least {min}"),
        });
    }
    Ok(value)
}

/// A number that must lie in `min..=max`: `default` when unset.
pub(super) fn number_in<T>(
    raw: Option<String>,
    var: &'static str,
    default: T,
    (min, max): (T, T),
) -> Result<T, ConfigError>
where
    T: std::str::FromStr + PartialOrd + fmt::Display + Copy,
    T::Err: fmt::Display,
{
    let value = number(raw, var, default, min)?;
    if value > max {
        return Err(ConfigError::Invalid {
            var,
            reason: format!("must be at most {max}"),
        });
    }
    Ok(value)
}

/// The limits on asked agents from their four variables (`asks` of the file).
pub(super) fn ask_limits(
    depth: Option<String>,
    per_job: Option<String>,
    running: Option<String>,
    timeout_secs: Option<String>,
) -> Result<AskLimits, ConfigError> {
    let timeout = number_in(
        timeout_secs,
        "ORCH_ASK_TIMEOUT_SECS",
        u64::try_from(orch_core::DEFAULT_ASK_TIMEOUT_SECS).unwrap_or(1800),
        ASK_TIMEOUT_SECS_RANGE,
    )?;
    Ok(AskLimits {
        depth: number_in(
            depth,
            "ORCH_ASK_MAX_DEPTH",
            orch_core::DEFAULT_ASK_DEPTH,
            ASK_DEPTH_RANGE,
        )?,
        per_job: number_in(
            per_job,
            "ORCH_ASK_MAX_PER_JOB",
            orch_core::DEFAULT_MAX_ASKS_PER_JOB,
            ASK_PER_JOB_RANGE,
        )?,
        running: number_in(
            running,
            "ORCH_ASK_MAX_RUNNING",
            orch_core::DEFAULT_MAX_RUNNING_ASKS,
            ASK_RUNNING_RANGE,
        )?,
        timeout: jiff::SignedDuration::from_secs(i64::try_from(timeout).unwrap_or(1800)),
    })
}

/// Parses an optional boolean variable with a default: `true`/`false`, `1`/`0`, `yes`/`no`,
/// `on`/`off`, in any case. Anything else is refused, never read as a default.
pub(super) fn flag(
    raw: Option<String>,
    var: &'static str,
    default: bool,
) -> Result<bool, ConfigError> {
    let Some(raw) = raw else { return Ok(default) };
    match raw.to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Ok(true),
        "false" | "0" | "no" | "off" => Ok(false),
        _ => Err(ConfigError::Invalid {
            var,
            reason: format!("{raw:?} is not true or false"),
        }),
    }
}
