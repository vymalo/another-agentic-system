//! A person's memory (`orchestrator.memory`) and the MCP server an outside agent reads it through (the surface `mcp`).

use super::text::{all_in, config_of, lacks};
use super::{Plan, spec};

pub(super) fn plan(plan: &mut Plan) {
    plan.check(
        "memory off (default): no memory and no mcp key in the configuration",
        spec(&[]),
        |out| lacks(&config_of(out, "config.yaml"), "^memory:|^mcp:|^    - mcp$"),
    );
    plan.check(
        "memory on: its section is there, and has no key",
        spec(&["--set", "orchestrator.memory.enabled=true"]),
        |out| all_in(&config_of(out, "config.yaml"), &[r"^memory: \{\}$"]),
    );
    plan.check(
        "the surface mcp: it is served, for the hosts that are named",
        spec(&[
            "--set",
            "orchestrator.surfaces={agui,thread-tools,mcp}",
            "--set",
            "orchestrator.mcp.allowedHosts={api.example.com}",
        ]),
        |out| {
            all_in(
                &config_of(out, "config.yaml"),
                &["^    - mcp$", "^mcp:$", "^    - api\\.example\\.com$"],
            )
        },
    );
    for (words, desc, sets) in [
        (
            "orchestrator.memory.enabled must be true or false",
            "a memory switch that is not a boolean",
            &["--set-string", "orchestrator.memory.enabled=yes"][..],
        ),
        (
            "orchestrator.mcp.allowedHosts is required",
            "the surface mcp for no host",
            &["--set", "orchestrator.surfaces={agui,thread-tools,mcp}"],
        ),
        (
            "orchestrator.mcp.allowedHosts is set without mcp",
            "hosts for a surface that is not served",
            &["--set", "orchestrator.mcp.allowedHosts={api.example.com}"],
        ),
    ] {
        plan.refused_says(words, desc, spec(sets));
    }
}
