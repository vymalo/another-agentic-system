//! The size of one run's sandbox (sys#1077): what an agent declares under `params.sandbox` of its `usage/v1` card
//! entry, and whether a sandbox of that size fits a rule's cap. The cap is on one run's command container limits,
//! never on a total, on concurrency or on what was consumed.
//!
//! Everything here fails closed: a declaration that cannot be read is no declaration, and no declaration, a local
//! sandbox or an absent limit does not fit any cap. Only an agent that says it has no sandbox at all passes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The largest quantity a declaration may say, 2^53 - 1: every JSON reader holds it exactly.
pub const MAX_SANDBOX_QUANTITY: u64 = (1 << 53) - 1;

/// The limits of the command container of one run. `None`: that resource has no limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SandboxSize {
    /// The CPU limit in millicores.
    pub cpu_millis: Option<u64>,
    /// The memory limit in bytes.
    pub memory_bytes: Option<u64>,
}

/// Where an agent's commands run, and how large that place may get.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxDeclaration {
    /// In a container of its own, bounded by these limits.
    Kubernetes(SandboxSize),
    /// Beside the agent, where nothing bounds one run.
    Local,
    /// The agent runs no commands.
    None,
}

/// Which limit of a sandbox a rule caps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxResource {
    /// Millicores.
    CpuMillis,
    /// Bytes.
    MemoryBytes,
}

/// A sandbox that does not fit a cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxTooLarge {
    /// The agent's limit; `None` when it is not known or there is none.
    pub size: Option<u64>,
}

impl SandboxDeclaration {
    /// Reads `{environment, limits?: {cpuMillis?, memoryBytes?}}`. `environment` is `kubernetes`, `local` or
    /// `none`; `limits` goes only with `kubernetes`; a limit is an integer from 1 to [`MAX_SANDBOX_QUANTITY`].
    /// Unknown members are ignored. `None` (undeclared) for anything else.
    pub fn from_value(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        let limits = object.get("limits");
        match object.get("environment")?.as_str()? {
            "kubernetes" => {
                let size = match limits {
                    Option::None => SandboxSize::default(),
                    Some(limits) => {
                        let limits = limits.as_object()?;
                        SandboxSize {
                            cpu_millis: quantity(limits.get("cpuMillis"))?,
                            memory_bytes: quantity(limits.get("memoryBytes"))?,
                        }
                    }
                };
                Some(Self::Kubernetes(size))
            }
            "local" if limits.is_none() => Some(Self::Local),
            "none" if limits.is_none() => Some(Self::None),
            _ => Option::None,
        }
    }
}

/// An absent limit is `Some(None)`; a member that is not a quantity is `None`.
fn quantity(value: Option<&Value>) -> Option<Option<u64>> {
    let Some(value) = value else {
        return Some(None);
    };
    // a whole number written as a double counts, as in the usage totals (a protobuf `Struct` has no integers);
    // 2^53 - 1 is exact as a double, so the comparisons are too
    let n = value.as_u64().or_else(|| {
        value
            .as_f64()
            .filter(|f| f.fract() == 0.0 && *f >= 1.0 && *f <= MAX_SANDBOX_QUANTITY as f64)
            .map(|f| f as u64)
    })?;
    (1..=MAX_SANDBOX_QUANTITY).contains(&n).then_some(Some(n))
}

/// Whether an agent that declares `declared` (`None`: nothing) fits a cap of `max` on `resource`.
///
/// # Errors
/// [`SandboxTooLarge`] when it does not, or when its size is not known.
pub fn sandbox_fits(
    declared: Option<&SandboxDeclaration>,
    resource: SandboxResource,
    max: u64,
) -> Result<(), SandboxTooLarge> {
    let size = match declared {
        Some(SandboxDeclaration::None) => return Ok(()),
        Some(SandboxDeclaration::Kubernetes(size)) => match resource {
            SandboxResource::CpuMillis => size.cpu_millis,
            SandboxResource::MemoryBytes => size.memory_bytes,
        },
        Some(SandboxDeclaration::Local) | Option::None => Option::None,
    };
    match size {
        Some(size) if size <= max => Ok(()),
        size => Err(SandboxTooLarge { size }),
    }
}

/// The caps a person's rules put on the sandboxes of a job, kept on the job for the agents it starts later (asked
/// agents, team members, the verifier). `None`: no rule for that resource.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxCaps {
    /// The largest CPU limit, in millicores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_millis: Option<u64>,
    /// The largest memory limit, in bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<u64>,
    /// The most seconds of commands the person's sandboxes may run in the UTC day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds_per_day: Option<u64>,
    /// The most seconds of commands the person's sandboxes may run in the UTC month.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds_per_month: Option<u64>,
}

impl SandboxCaps {
    /// Whether nothing is capped.
    pub fn is_empty(&self) -> bool {
        *self == SandboxCaps::default()
    }

    /// Whether the size of a sandbox is capped.
    pub fn caps_size(&self) -> bool {
        self.cpu_millis.is_some() || self.memory_bytes.is_some()
    }

    /// Whether an agent that declares `declared` fits every cap on the size, the CPU first. The caps on the time
    /// are held against what the person used, which this does not know.
    ///
    /// # Errors
    /// The first cap it does not fit: the resource, its `max` and what the agent's size is.
    pub fn check(
        &self,
        declared: Option<&SandboxDeclaration>,
    ) -> Result<(), (SandboxResource, u64, SandboxTooLarge)> {
        for (resource, max) in [
            (SandboxResource::CpuMillis, self.cpu_millis),
            (SandboxResource::MemoryBytes, self.memory_bytes),
        ] {
            if let Some(max) = max {
                sandbox_fits(declared, resource, max).map_err(|e| (resource, max, e))?;
            }
        }
        Ok(())
    }
}

impl SandboxResource {
    /// The `limit` name a refusal carries.
    pub const fn limit_name(self) -> &'static str {
        match self {
            SandboxResource::CpuMillis => "sandbox_cpu_millis",
            SandboxResource::MemoryBytes => "sandbox_memory_bytes",
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(value: Value) -> Option<SandboxDeclaration> {
        SandboxDeclaration::from_value(&value)
    }

    fn kubernetes(cpu_millis: Option<u64>, memory_bytes: Option<u64>) -> SandboxDeclaration {
        SandboxDeclaration::Kubernetes(SandboxSize {
            cpu_millis,
            memory_bytes,
        })
    }

    #[test]
    fn well_formed_declarations_are_read() {
        assert_eq!(
            read(json!({"environment": "kubernetes",
                        "limits": {"cpuMillis": 500, "memoryBytes": 2_147_483_648_u64}})),
            Some(kubernetes(Some(500), Some(2_147_483_648)))
        );
        assert_eq!(
            read(json!({"environment": "kubernetes", "limits": {}})),
            Some(kubernetes(None, None))
        );
        assert_eq!(
            read(json!({"environment": "kubernetes", "x": 1})),
            Some(kubernetes(None, None))
        );
        assert_eq!(
            read(json!({"environment": "local"})),
            Some(SandboxDeclaration::Local)
        );
        assert_eq!(
            read(json!({"environment": "none"})),
            Some(SandboxDeclaration::None)
        );
        assert_eq!(
            read(json!({"environment": "kubernetes",
                        "limits": {"cpuMillis": MAX_SANDBOX_QUANTITY}})),
            Some(kubernetes(Some(MAX_SANDBOX_QUANTITY), None))
        );
        assert_eq!(
            read(json!({"environment": "kubernetes", "limits": {"cpuMillis": 500.0}})),
            Some(kubernetes(Some(500), None))
        );
    }

    #[test]
    fn anything_else_is_undeclared() {
        for bad in [
            json!(null),
            json!("kubernetes"),
            json!({}),
            json!({"environment": "docker"}),
            json!({"environment": "Kubernetes"}),
            json!({"environment": "local", "limits": {}}),
            json!({"environment": "none", "limits": {}}),
            json!({"environment": "kubernetes", "limits": 1}),
            json!({"environment": "kubernetes", "limits": null}),
            json!({"environment": "kubernetes", "limits": {"cpuMillis": 0}}),
            json!({"environment": "kubernetes", "limits": {"cpuMillis": -1}}),
            json!({"environment": "kubernetes", "limits": {"cpuMillis": 1.5}}),
            json!({"environment": "kubernetes", "limits": {"cpuMillis": "500"}}),
            json!({"environment": "kubernetes", "limits": {"cpuMillis": null}}),
            json!({"environment": "kubernetes",
                   "limits": {"cpuMillis": 500, "memoryBytes": MAX_SANDBOX_QUANTITY + 1}}),
        ] {
            assert_eq!(read(bad.clone()), None, "{bad}");
        }
    }

    #[test]
    fn a_cap_holds_each_row_of_the_table() {
        use SandboxResource::{CpuMillis, MemoryBytes};
        let sized = kubernetes(Some(500), Some(1024));
        let too_large = |size| Err(SandboxTooLarge { size });
        assert_eq!(
            sandbox_fits(Some(&SandboxDeclaration::None), CpuMillis, 1),
            Ok(())
        );
        assert_eq!(sandbox_fits(Some(&sized), CpuMillis, 500), Ok(()));
        assert_eq!(
            sandbox_fits(Some(&sized), CpuMillis, 499),
            too_large(Some(500))
        );
        assert_eq!(sandbox_fits(Some(&sized), MemoryBytes, 1024), Ok(()));
        assert_eq!(
            sandbox_fits(Some(&sized), MemoryBytes, 1023),
            too_large(Some(1024))
        );
        let memory_only = kubernetes(None, Some(1024));
        assert_eq!(
            sandbox_fits(Some(&memory_only), CpuMillis, u64::MAX),
            too_large(None)
        );
        assert_eq!(
            sandbox_fits(Some(&SandboxDeclaration::Local), MemoryBytes, u64::MAX),
            too_large(None)
        );
        assert_eq!(sandbox_fits(None, MemoryBytes, u64::MAX), too_large(None));
    }

    #[test]
    fn caps_report_the_first_resource_that_does_not_fit() {
        let caps = SandboxCaps {
            seconds_per_day: Some(1),
            seconds_per_month: Some(1),
            cpu_millis: Some(500),
            memory_bytes: Some(1024),
        };
        assert_eq!(caps.check(Some(&SandboxDeclaration::None)), Ok(()));
        assert_eq!(caps.check(Some(&kubernetes(Some(500), Some(1024)))), Ok(()));
        assert_eq!(
            caps.check(Some(&kubernetes(Some(500), Some(2048)))),
            Err((
                SandboxResource::MemoryBytes,
                1024,
                SandboxTooLarge { size: Some(2048) }
            ))
        );
        assert_eq!(
            caps.check(None).map_err(|(r, ..)| r.limit_name()),
            Err("sandbox_cpu_millis")
        );
        assert_eq!(SandboxCaps::default().check(None), Ok(()));
        assert!(SandboxCaps::default().is_empty());
    }
}
