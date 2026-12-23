//! Agents with other names (ADR 0049).

use super::spec;
use super::text::{config_of, has, lacks};
use super::{Chart, Plan};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let ws_values = file("tests/web-search.values.yaml");
    plan.require(spec(&[]));
    plan.check("agents: the coder is shown as Adam, under its id coder and with no aliases until the pinned image reads them", spec(&[]), |out| { let cfg = &config_of(out, "agents.yaml"); Ok(has(cfg, "^  id: coder$")? && has(cfg, "^  name: Adam$")? && lacks(cfg, "aliases")?) });
    plan.check(
        "agents: its card, its token variable and its Service keep the name coder",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "agents.yaml");
            Ok(has(
                cfg,
                r#"cardUrl: http://coder\.another-agentic-system\.svc:8080/"#,
            )? && has(cfg, "tokenEnv: CODER_A2A_TOKEN")?)
        },
    );
    plan.refuses("refused: an alias that is the agent's own id", spec(&["--set-json", r#"agents=[{"id":"chat","name":"Chat","aliases":["chat"],"cardUrl":"http://c/","wire":"a2a","tokenEnv":"CHAT_A2A_TOKEN"}]"#]));
    plan.refuses("refused: an alias that is another agent's id", spec(&["--set-json", r#"agents=[{"id":"chat","name":"Chat","aliases":["adam"],"cardUrl":"http://c/","wire":"a2a","tokenEnv":"CHAT_A2A_TOKEN"},{"id":"adam","name":"Adam","cardUrl":"http://a/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.refuses("refused: an alias that two agents share", spec(&["--set-json", r#"agents=[{"id":"chat","name":"Chat","aliases":["x"],"cardUrl":"http://c/","wire":"a2a","tokenEnv":"CHAT_A2A_TOKEN"},{"id":"adam","name":"Adam","aliases":["x"],"cardUrl":"http://a/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"}]"#]));
    plan.accepts("agents: a tool server may name an agent by its alias", spec(&["-f", &ws_values, "--set-json", r#"agents=[{"id":"adam","name":"Adam","aliases":["coder"],"cardUrl":"http://a/","wire":"a2a","tokenEnv":"CODER_A2A_TOKEN"},{"id":"chat","name":"Chat","cardUrl":"http://c/","wire":"a2a","tokenEnv":"CHAT_A2A_TOKEN"}]"#]));
}
