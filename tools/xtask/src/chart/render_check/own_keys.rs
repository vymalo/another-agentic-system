//! A person's own model keys (ADR 0137): off by default, passed through when the value is set, `https` only.

use super::text::{all_in, awk_out, config_of, lacks, plain_secret_in_config, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let on = file("tests/own-keys.values.yaml");
    let ca = file("tests/own-keys-ca.values.yaml");

    plan.check(
        "own keys off by default: the config has no ownKeys key and the render says nothing of it",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(cfg, "ownKeys")? && lacks(out, "ownKeys")?)
        },
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.ownKeys is empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "{}",
                    &awk_out("/^  ownKeys:/{print $2; exit}", &values)?,
                )?
                .0)
            },
        );
    }
    plan.check(
        "own keys on: the section is the value as given, and holds no secret",
        spec(&["-f", &on]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^ownKeys:$",
                    "^  providers:$",
                    "^  - openai$",
                    "^    address: https://bao.example:8200$",
                    "^    url: https://gateway.example:8443$",
                ],
            )
        },
    );
    plan.check("own keys on: it does not need cloudAgents, and every secret key of the configuration is still a reference", spec(&["-f", &on]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(lacks(cfg, "^cloudAgents:")? && plain_secret_in_config(cfg)?.is_empty()) });
    plan.refused_says(
        "orchestrator.ownKeys.allowInsecure is not allowed",
        "an insecure own-keys address",
        spec(&[
            "-f",
            &on,
            "--set",
            "orchestrator.ownKeys.allowInsecure=true",
        ]),
    );
    plan.refused_says(
        "orchestrator.ownKeys.vault.address must be an https:// URL",
        "an own-keys vault over http",
        spec(&[
            "-f",
            &on,
            "--set",
            "orchestrator.ownKeys.vault.address=http://bao.example:8200",
        ]),
    );
    plan.accepts(
        "own keys: the gateway's internal API follows the model connection's rule, http or https (no key crosses it)",
        spec(&["-f", &on, "--set", "orchestrator.ownKeys.gateway.url=http://gateway.example:8443"]),
    );
    plan.refused_says(
        "orchestrator.ownKeys.gateway.url must be an http:// or https:// URL",
        "an own-keys gateway address that is neither",
        spec(&[
            "-f",
            &on,
            "--set",
            "orchestrator.ownKeys.gateway.url=ftp://gateway.example",
        ]),
    );
    // a private CA for the vault and the gateway: mounted from provisioner.caBundles, with the provisioner off
    plan.check("own keys with private CAs: the files are mounted from caBundles and the configuration names them", spec(&["-f", &on, "-f", &ca]), |out| all_in(out, &[r#"mountPath: "/etc/orchestrator-ca/gateway/ca.crt""#, r#"mountPath: "/etc/orchestrator-ca/openbao/ca.crt""#, "caFile: /etc/orchestrator-ca/gateway/ca.crt"]));
    plan.refused_says(
        "orchestrator.ownKeys.gateway.caFile is",
        "an own-keys CA file that no caBundles entry mounts",
        spec(&[
            "-f",
            &on,
            "--set",
            "orchestrator.ownKeys.gateway.caFile=/etc/orchestrator-ca/gateway/ca.crt",
        ]),
    );
    plan.refused_says(
        "unless orchestrator.ownKeys or orchestrator.projects.gateway names the file",
        "a CA bundle that nothing reads",
        spec(&[
            "-f",
            &on,
            "-f",
            &ca,
            "--set",
            "orchestrator.ownKeys.vault.caFile=null",
        ]),
    );
    plan.refused_says(
        "orchestrator.ownKeys.gateway.audience is required",
        "own keys with no gateway audience",
        spec(&[
            "-f",
            &on,
            "--set-json",
            r#"orchestrator.ownKeys.gateway={"url":"https://gateway.example:8443"}"#,
        ]),
    );
    plan.refused_says(
        "orchestrator.ownKeys.providers must be a list",
        "own keys with no provider",
        spec(&["-f", &on, "--set-json", "orchestrator.ownKeys.providers=[]"]),
    );
    plan.refused_says(
        "orchestrator.ownKeys must be a map",
        "own keys that are not a map",
        spec(&["--set", "orchestrator.ownKeys=on"]),
    );
}
