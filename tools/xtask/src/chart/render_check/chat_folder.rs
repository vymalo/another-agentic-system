//! The chat agent's folder is the dev stack's.
//!
//! With every option off, the chat's folder and the checksum its pods carry are those of
//! tests/golden/chat-default.yaml (made from the chart at origin/main 4dd7c27, before the browser agent
//! and S3): a change there restarts the chat on the next sync, so it is on purpose or not at all.
//! Regenerate with `helm template ... | cargo xtask chart golden chat >
//! deploy/chart/tests/golden/chat-default.yaml`.

use anyhow::{Context, Result};

use super::text::{doc, has, lacks, same_file};
use super::{Chart, Plan};
use super::{grep, spec};
use crate::chart::golden::{Kind, filter};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    plan.require(spec(&[]));
    {
        let golden = file("tests/golden/chat-default.yaml");
        plan.check("everything off: the chat's folder and its checksum/agent are the golden's, byte for byte (the chat does not restart)", spec(&[]), move |out| golden_chat(out, &golden));
    }
    plan.plain(
        "files/chat/instructions.md is dev/agents/chat/agent/instructions.md",
        || {
            same_file(
                "deploy/chart/files/chat/instructions.md",
                "dev/agents/chat/agent/instructions.md",
            )
        },
    );
    plan.plain(
        "files/chat/subagents/planner.md is dev/agents/chat/agent/subagents/planner.md",
        || {
            same_file(
                "deploy/chart/files/chat/subagents/planner.md",
                "dev/agents/chat/agent/subagents/planner.md",
            )
        },
    );
    plan.plain(
        "files/chat/subagents/writer.md is dev/agents/chat/agent/subagents/writer.md",
        || {
            same_file(
                "deploy/chart/files/chat/subagents/writer.md",
                "dev/agents/chat/agent/subagents/writer.md",
            )
        },
    );
    plan.plain("files/chat/subagents/researcher/instructions.md is dev/agents/chat/agent/subagents/researcher/instructions.md", || same_file("deploy/chart/files/chat/subagents/researcher/instructions.md", "dev/agents/chat/agent/subagents/researcher/instructions.md"));
    plan.plain(
        "files/chat/modes/direct.md is dev/agents/chat/agent/modes/direct.md",
        || {
            same_file(
                "deploy/chart/files/chat/modes/direct.md",
                "dev/agents/chat/agent/modes/direct.md",
            )
        },
    );
    plan.plain(
        "files/chat/modes/plan.md is dev/agents/chat/agent/modes/plan.md",
        || {
            same_file(
                "deploy/chart/files/chat/modes/plan.md",
                "dev/agents/chat/agent/modes/plan.md",
            )
        },
    );
    // The modes a person picks (`agent-mode/v1`, ADR 0109): the ConfigMap carries both and the volume mounts them at `modes/`.
    plan.check(
        "the chat's folder has its two modes, exactly one of them the default",
        spec(&[]),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent");
            Ok(has(sec, "^  mode-direct.md: [|]$")?
                && has(sec, "^  mode-plan.md: [|]$")?
                && grep(&["-c"], "^    default: true$", sec)?.1.trim() == "1")
        },
    );
    plan.check(
        "the chat mounts its modes at modes/ (direct, plan)",
        spec(&[]),
        |out| {
            Ok(grep(
                &["-Fq"],
                "{ key: mode-direct.md, path: modes/direct.md }",
                out,
            )?
            .0 && grep(&["-Fq"], "{ key: mode-plan.md, path: modes/plan.md }", out)?.0)
        },
    );
    // Without the search pod the researcher has no search to name: its `tools:` line is dropped (a pattern that matches nothing is refused by
    // adam-agent at startup), it has no mcp.json, and the chat is not let into a pod that is not there.
    plan.require(spec(&[]));
    plan.check("no search pod: the chat's folder has the researcher, without a tools pattern and without an mcp.json", spec(&[]), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-chat-agent"); Ok(has(sec, "^  subagent-researcher.md: [|]$")? && lacks(sec, "tools: .[^ ]*search__")? && lacks(sec, "subagent-researcher-mcp.json")?) });
    plan.check("no search pod: the chat has no search bearer and the folder has no mcp.json of the researcher", spec(&[]), |out| { Ok(lacks(out, "SEARCH_MCP_TOKEN")? && lacks(out, "path: subagents/researcher/mcp.json")?) });
}

/// The chat's folder and its `checksum/agent` in the render are the golden's, byte for byte
/// (`cargo xtask chart golden chat`).
fn golden_chat(render: &str, golden: &str) -> Result<bool> {
    let golden = std::fs::read(golden).with_context(|| format!("read {golden}"))?;
    Ok(filter(Kind::Chat, render).as_bytes() == golden)
}
