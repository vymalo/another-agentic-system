//! The platform's agent registry (`orchestrator.agents.registry`).

use super::text::{all_in, awk_out, config_of, lacks, plain_secret_in_config, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let registry_values = file("tests/registry.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "agent registry off by default: the config has no registry key at all",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "registry")
        },
    );
    plan.check(
        "agent registry off by default: no registry token is asked of the AWS secret or mounted",
        spec(&[]),
        |out| lacks(out, "agent-registry-token|agent_registry_token"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.agents.registry.url is empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    r#""""#,
                    &awk_out(
                        "/^  agents:/{a=1} a && /^      url:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &registry_values]));
    plan.check("agent registry on: agents.registry has the url and the token as a { file } reference, beside agents.file", spec(&["-f", &registry_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  file: agents.yaml$", "^  registry:$", r#"^    url: "http://another-agentic-registry.another-agentic-platform.svc:8080/registry"$"#, r#"^    token: \{ file: /run/secrets/orchestrator/agent-registry-token \}$"#]) });
    plan.check("agent registry on: the token is the AWS property named in the values, mounted where the config reads it", spec(&["-f", &registry_values]), |out| all_in(out, &["^    - secretKey: agent-registry-token$", "^        property: agent_registry_token$", "^              - key: agent-registry-token$", "^                path: agent-registry-token$"]));
    plan.check(
        "agent registry on: every secret key of the configuration is still a reference",
        spec(&["-f", &registry_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "agent registry on: the token is no inline value in the config",
        spec(&["-f", &registry_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "registry.*token: [^{ ]")
        },
    );
    plan.refuses(
        "refused: an agent registry url with no token property",
        spec(&[
            "--set",
            "orchestrator.agents.registry.url=http://reg.example.svc:8080",
        ]),
    );
    plan.refuses(
        "refused: an agent registry token property with no url",
        spec(&[
            "--set",
            "orchestrator.agents.registry.tokenProperty=agent_registry_token",
        ]),
    );
    plan.refuses(
        "refused: an agent registry url with a credential",
        spec(&[
            "-f",
            &registry_values,
            "--set",
            "orchestrator.agents.registry.url=http://user:pw@reg.example.svc:8080",
        ]),
    );
    plan.refuses(
        "refused: an agent registry url that is not http or https",
        spec(&[
            "-f",
            &registry_values,
            "--set",
            "orchestrator.agents.registry.url=ftp://reg.example.svc",
        ]),
    );
    plan.refuses(
        "refused: an agent registry url with a query",
        spec(&[
            "-f",
            &registry_values,
            "--set",
            "orchestrator.agents.registry.url=http://reg.example.svc/x?token=y",
        ]),
    );
    plan.refuses(
        "refused: an agent registry token given as a number (a value is never a reference)",
        spec(&[
            "-f",
            &registry_values,
            "--set",
            "orchestrator.agents.registry.tokenProperty=12",
        ]),
    );
}
