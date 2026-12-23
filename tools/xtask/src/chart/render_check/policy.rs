//! The two ingress rules of the orchestrator's `NetworkPolicy`, to the API port and to the agents'.

use anyhow::Result;

use super::grep;
use super::text::{all_in, awk_out, doc, has};
use crate::chart::golden::{Kind, filter};

fn policy(render: &str) -> String {
    doc(render, "NetworkPolicy", "another-agentic-orchestrator")
}

/// From `ingress:` to the API port's line.
fn api_rule(render: &str) -> Result<String> {
    let program = "/^  ingress:$/ { on = 1 } on { print } on && /^          port: 8080$/ { exit }";
    awk_out(program, &policy(render))
}

/// From after the API port's line to the agents' port's.
fn agent_rule(render: &str) -> Result<String> {
    let after = awk_out(
        "done { print } /^          port: 8080$/ { done = 1 }",
        &policy(render),
    )?;
    awk_out("{ print } /^          port: 8082$/ { exit }", &after)
}

pub fn api_rule_has(render: &str, pattern: &str) -> Result<bool> {
    has(&api_rule(render)?, pattern)
}

pub fn api_rule_lacks(render: &str, pattern: &str) -> Result<bool> {
    Ok(!api_rule_has(render, pattern)?)
}

pub fn agent_rule_all(render: &str, patterns: &[&str]) -> Result<bool> {
    all_in(&agent_rule(render)?, patterns)
}

pub fn agent_rule_lacks(render: &str, pattern: &str) -> Result<bool> {
    Ok(!has(&agent_rule(render)?, pattern)?)
}

/// The orchestrator's Service and policies are the golden's, line for line, blank lines aside (helm
/// versions differ on the blank line that ends a document).
pub fn same_objects(render: &str, golden: &str) -> Result<bool> {
    let lines = |text: &str| Ok::<_, anyhow::Error>(grep(&["-v"], "^$", text)?.1);
    Ok(lines(&filter(Kind::Internal, render))? == lines(golden)?)
}
