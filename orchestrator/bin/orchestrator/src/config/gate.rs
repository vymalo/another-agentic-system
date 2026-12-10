//! The verification gate (ADR 0018): the variables and their parse.

use std::collections::BTreeMap;
use std::fmt;

use orch_app::{
    AgentDirectory, AgentEntry, DEFAULT_MAX_ATTEMPTS_CAP, GateLayer, GateRules, Layer,
    MAX_ATTEMPTS_CAP_CEILING, known_sources,
};
use orch_core::{
    AgentId, CheckSource, DEFAULT_CI_TIMEOUT_SECS, DEFAULT_MAX_ATTEMPTS,
    DEFAULT_VERIFIER_TIMEOUT_SECS, GatePolicy,
};

use super::error::ConfigError;
use super::values::number;

/// The raw values of the gate's environment variables (blank already counted as unset).
pub(super) struct GateVars {
    pub(super) gate: Option<String>,
    pub(super) max_attempts: Option<String>,
    pub(super) max_attempts_cap: Option<String>,
    pub(super) verifier: Option<String>,
    pub(super) verifier_timeout_secs: Option<String>,
    pub(super) ci_timeout: Option<String>,
    pub(super) ci_required: Option<String>,
    /// Why `ci` cannot be honoured in this process, when it cannot.
    pub(super) ci_refusal: Option<&'static str>,
}

/// Why `ci` is refused when no CI webhook surface is mounted.
pub const NO_CI_SURFACE: &str = "no CI webhook surface is mounted (ORCH_SURFACES)";

pub(super) fn gate_var(var: &'static str, e: impl fmt::Display) -> ConfigError {
    ConfigError::Invalid {
        var,
        reason: e.to_string(),
    }
}

/// The deployment's gate and the rules, from the environment, then every target's entry put on
/// top of it. Every refusal is a startup error (78): a gate that could not be honoured must not
/// quietly become no gate.
pub(super) fn parse_gate(
    vars: GateVars,
    agents: &[AgentEntry],
    aliases: &BTreeMap<AgentId, AgentId>,
    targets: &BTreeMap<AgentId, GateLayer>,
) -> Result<(GatePolicy, GateRules), ConfigError> {
    let cap = number(
        vars.max_attempts_cap,
        "ORCH_MAX_ATTEMPTS_CAP",
        DEFAULT_MAX_ATTEMPTS_CAP,
        1,
    )?;
    if cap > MAX_ATTEMPTS_CAP_CEILING {
        return Err(gate_var(
            "ORCH_MAX_ATTEMPTS_CAP",
            format!("{cap} is above the ceiling of {MAX_ATTEMPTS_CAP_CEILING}"),
        ));
    }
    let mut rules = GateRules::new(cap);
    if let Some(reason) = vars.ci_refusal {
        rules = rules.refusing(CheckSource::Ci, reason);
    }
    let at = Layer::Deployment;

    let mut policy = GatePolicy::default();
    if let Some(list) = vars.gate {
        let mut sources = Vec::new();
        for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let source = CheckSource::from_config_name(name).ok_or_else(|| {
                gate_var(
                    "ORCH_GATE",
                    format!("unknown source {name:?} (one of: {})", known_sources()),
                )
            })?;
            if let Some(refusal) = rules.refuse_source(&at, source) {
                return Err(gate_var("ORCH_GATE", refusal));
            }
            sources.push(source);
        }
        if sources.is_empty() {
            return Err(gate_var(
                "ORCH_GATE",
                format!("names no source (one of: {})", known_sources()),
            ));
        }
        policy.require = sources.into_iter().collect();
    }
    // How long a job waits for CI (ADR 0017). Read for every gate, not only one that requires
    // `ci`: an agent's own gate may require it, and its `ci.timeoutSecs` overrides this.
    let ci_timeout = number(
        vars.ci_timeout,
        "ORCH_CI_TIMEOUT_SECS",
        DEFAULT_CI_TIMEOUT_SECS,
        1,
    )?;
    policy.ci.timeout = jiff::SignedDuration::from_secs(ci_timeout);
    if let Some(list) = vars.ci_required {
        if let Some(refusal) = rules.refuse_ci_settings(&at) {
            return Err(gate_var("ORCH_CI_REQUIRED", refusal));
        }
        policy.ci.required = list
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_owned)
            .collect();
        if policy.ci.required.is_empty() {
            return Err(gate_var("ORCH_CI_REQUIRED", "names no check"));
        }
    }
    // A cap below the default lowers the default with it; an attempts value that is set is taken
    // as written and must fit.
    let attempts = number(
        vars.max_attempts,
        "ORCH_MAX_ATTEMPTS",
        DEFAULT_MAX_ATTEMPTS.min(cap),
        1,
    )?;
    if attempts > cap {
        return Err(gate_var(
            "ORCH_MAX_ATTEMPTS",
            format!("{attempts} is above ORCH_MAX_ATTEMPTS_CAP ({cap})"),
        ));
    }
    policy.max_attempts = attempts;
    if let Some(verifier) = vars.verifier {
        if let Some(refusal) = rules.refuse_verifier_setting(&at) {
            return Err(gate_var("ORCH_VERIFIER", refusal));
        }
        policy.verifier = Some(AgentId::new(verifier));
    }
    // The wait for the verifier is the deployment's to set; it bounds how long a thread waits
    // for a verdict, whatever the agent (ADR 0018).
    let verifier_timeout = number(
        vars.verifier_timeout_secs,
        "ORCH_VERIFIER_TIMEOUT_SECS",
        DEFAULT_VERIFIER_TIMEOUT_SECS,
        1,
    )?;
    policy.set_verifier_timeout_secs(verifier_timeout);

    // Each target's entry on top of the deployment, then every agent's verifier against the
    // configured agents. Both name the agent at fault.
    let refused = |e: orch_app::GateError| ConfigError::Gate {
        context: "AGENTS_FILE",
        reason: e.to_string(),
    };
    // The deployment's own policy first, so a fault in it is not blamed on an agent's entry.
    rules
        .check_policy(&policy, &at)
        .map_err(|e| gate_var("ORCH_GATE", e))?;
    for (id, layer) in targets {
        rules
            .for_target(&policy, id, Some(layer))
            .map_err(refused)?;
    }
    rules
        .validate(
            &policy,
            targets,
            &AgentDirectory::new(agents.to_vec()).with_aliases(aliases.clone()),
        )
        .map_err(|e| match e {
            // A verifier the deployment names is the variable's fault, not a file's.
            e @ orch_app::GateError::UnknownVerifier {
                layer: Layer::Deployment,
                ..
            } => gate_var("ORCH_VERIFIER", e),
            e => refused(e),
        })?;
    Ok((policy, rules))
}
