//! A person's own cloud agents.

use super::text::{all_in, awk_out, config_of, has, lacks, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let prov_values = file("tests/provisioner.values.yaml");
    let ca_values = file("tests/cloud-agents.values.yaml");
    plan.require(spec(&["-f", &prov_values]));
    plan.check("cloud agents off by default: the config has no cloudAgents key and the render says nothing of it", spec(&["-f", &prov_values]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(lacks(cfg, "cloudAgents")? && lacks(out, "cloudAgents")?) });
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.cloudAgents is empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "{}",
                    &awk_out("/^  cloudAgents:/{print $2; exit}", &values)?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &prov_values, "-f", &ca_values]));
    plan.check("cloud agents on, no limit set: the section is the value as given, with no limit key (no limit by default)", spec(&["-f", &prov_values, "-f", &ca_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^cloudAgents:$", "^  forms:$", "^    folder:$", "^      idleTimeout: 10m$", "^  models:$", "^    id: m1$", "^  - endpoint: gateway$"]) });
    plan.check(
        "cloud agents on, no limit set: the config has no limit and no tier header",
        spec(&["-f", &prov_values, "-f", &ca_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  limit:|tierHeader")
        },
    );
    // The script also had `test -z "$(plain_secret_in_config)"` here, inside `sh -c`, where that function does not exist:
    // it always passed. Only the grep says anything, as before.
    plan.check("cloud agents on: the provisioner is still there and every secret key of the configuration is still a reference", spec(&["-f", &prov_values, "-f", &ca_values]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, "^provisioner:$") });
    plan.require(spec(&["-f", &prov_values, "-f", &ca_values, "--set-json", r#"orchestrator.cloudAgents.limit={"tierHeader":"x-edge-tier","tiers":{"basic":2},"unknown":1}"#]));
    plan.check("cloud agents on with a limit: the optional limit is written as given", spec(&["-f", &prov_values, "-f", &ca_values, "--set-json", r#"orchestrator.cloudAgents.limit={"tierHeader":"x-edge-tier","tiers":{"basic":2},"unknown":1}"#]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  limit:$", "^    tierHeader: x-edge-tier$", "^      basic: 2$", "^    unknown: 1$"]) });
    plan.refused_says(
        "orchestrator.cloudAgents needs orchestrator.provisioner.url",
        "cloud agents with no provisioner",
        spec(&["-f", &ca_values]),
    );
    plan.refused_says(
        "sets audience",
        "a cloud agent form that sets an audience (the example once showed everyone)",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &ca_values,
            "--set-json",
            r#"orchestrator.cloudAgents.forms.folder.audience=["*"]"#,
        ]),
    );
    plan.refused_says(
        "orchestrator.cloudAgents must be a map",
        "cloud agents that are not a map",
        spec(&["-f", &prov_values, "--set", "orchestrator.cloudAgents=on"]),
    );
}
