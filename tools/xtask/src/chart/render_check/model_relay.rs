//! The model relay (`orchestrator.modelRelay`, ADR 0063): off by default, and refused without what it
//! needs.

use super::text::{all_in, config_of, lacks};
use super::{Chart, Plan, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let on = chart.file("tests/model-relay.values.yaml");
    let on = ["-f", on.as_str()];
    let with = |sets: &[&str]| spec(&[&on[..], sets].concat());

    plan.require(spec(&[]));
    plan.check("model relay off (default): no section", spec(&[]), |out| {
        lacks(out, "modelRelay")
    });
    plan.require(spec(&on));
    plan.check(
        "model relay on: the section as it was written",
        spec(&on),
        |out| {
            all_in(
                &config_of(out, "config.yaml"),
                &[
                    "^modelRelay:$",
                    "^    id: deep$",
                    "^    upstream: vendor/fast-1$",
                    r"^  threadTokenBudget: 2(000000|e\+06)$",
                ],
            )
        },
    );
    plan.refused_says(
        "needs orchestrator.leaf.enabled",
        "a model relay with nothing to sign its calls",
        with(&["--set", "orchestrator.leaf.enabled=false"]),
    );
    plan.refused_says(
        "orchestrator.modelRelay.models must name at least one model",
        "a model relay with no model",
        spec(&["--set", "orchestrator.modelRelay.threadTokenBudget=5"]),
    );
    plan.refused_says(
        "needs orchestrator.tasks.baseUrl",
        "a model relay with no endpoint",
        with(&["--set", "orchestrator.tasks.baseUrl="]),
    );
}
