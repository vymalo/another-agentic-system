//! A person's own cloud agents.

use super::text::{all_in, awk_out, config_of, has, lacks, plain_secret_in_config, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    documents(plan, chart);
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
    plan.check("cloud agents on: the provisioner is still there and every secret key of the configuration is still a reference", spec(&["-f", &prov_values, "-f", &ca_values]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(has(cfg, "^provisioner:$")? && plain_secret_in_config(cfg)?.is_empty()) });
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

/// The server of people's documents, which takes the person's stamp (ADR 0138).
fn documents(plan: &mut Plan, chart: &Chart) {
    let files = [
        "tests/bff-only.values.yaml",
        "tests/edge-stamp.values.yaml",
        "tests/provisioner.values.yaml",
        "tests/cloud-agents.values.yaml",
        "tests/documents.values.yaml",
    ]
    .map(|path| chart.file(path));
    let on = |more: &[&str]| {
        let values = files.iter().flat_map(|file| ["-f", file.as_str()]);
        spec(&values.chain(more.iter().copied()).collect::<Vec<_>>())
    };
    plan.check(
        "the document server off by default: nothing in the render sends a person's stamp",
        spec(&[]),
        |out| lacks(out, "personStamp"),
    );
    plan.require(on(&[]));
    plan.check(
        "the document server on: it takes the stamp, and no credential, agent or default beside it",
        on(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(all_in(
                cfg,
                &[
                    "^    id: documents$",
                    "^    personStamp: true$",
                    "^    url: http://knowledge.documents.svc:8310/mcp$",
                ],
            )? && lacks(cfg, "^    (bearer|signing|agents|defaultFor):")?)
        },
    );
    plan.refused_saying(
        "orchestrator.toolServers.documents needs auth.mode edge or jwt_or_edge",
        "a document server where nobody reads the edge's stamp",
        on(&["--set", "auth.mode=jwt"]),
    );
    plan.refused_saying(
        "needs orchestrator.cloudAgents.toolServers to list `documents`",
        "a document server no cloud agent may name",
        on(&["--set", "orchestrator.cloudAgents.toolServers=null"]),
    );
    plan.refused_saying(
        "orchestrator.toolServers.documents.defaultFor",
        "a document server attached to threads",
        on(&[
            "--set",
            "orchestrator.toolServers.documents.defaultFor={chat}",
        ]),
    );
    plan.refused_saying(
        "orchestrator.toolServers.documents.url must be",
        "a document server with no address",
        on(&["--set", "orchestrator.toolServers.documents.url="]),
    );
}
