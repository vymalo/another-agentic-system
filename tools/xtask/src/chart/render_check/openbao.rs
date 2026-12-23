//! The OpenBao secret store (`orchestrator.secrets.store`).

use super::text::{all_in, awk_out, config_of, doc, has, lacks, plain_secret_in_config, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let openbao_values = file("tests/openbao.values.yaml");
    plan.require(spec(&[]));
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.secrets.store is postgres by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "postgres",
                    &awk_out(
                        "/^  secrets:/{m=1} m && /^    store:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.check(
        "openbao off (default): the config has no openbao key at all, and no secrets section",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(!grep(&["-Eqi"], "openbao", cfg)?.0 && lacks(cfg, "^secrets:")?)
        },
    );
    plan.check(
        "openbao off (default): no token property, key, CA volume or mount anywhere in the render",
        spec(&[]),
        |out| lacks(out, "openbao|bao_token"),
    );
    plan.require(spec(&["-f", &openbao_values]));
    plan.check("openbao on: the configuration names the store, the address, the mount, the token as a { file } reference and the CA file", spec(&["-f", &openbao_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^secrets:$", "^  store: openbao$", "^  openbao:$", r#"^    address: "https://bao.example.svc:8200"$"#, r#"^    mount: "secret"$"#, r#"^    token: \{ file: /run/secrets/orchestrator/openbao-token \}$"#, "^    caFile: /run/secrets/openbao-ca/ca.crt$"]) });
    plan.check("openbao on: the token is no inline value in the config, and every secret key of it is still a reference", spec(&["-f", &openbao_values]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(lacks(cfg, r"^ +token: [^{ ]")? && plain_secret_in_config(cfg)?.is_empty()) });
    plan.check(
        "openbao on: the configuration has no sealed Postgres store beside it",
        spec(&["-f", &openbao_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  pg:|store: pg")
        },
    );
    plan.check("openbao on: the orchestrator's ExternalSecret reads the token from the property named in the values, as openbao-token", spec(&["-f", &openbao_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); all_in(sec, &["^    - secretKey: openbao-token$", "^        property: openbao_token$"]) });
    plan.check(
        "openbao on: the orchestrator mounts the token as a file (path openbao-token)",
        spec(&["-f", &openbao_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^              - key: openbao-token$",
                    "^                path: openbao-token$",
                ],
            )
        },
    );
    plan.check("openbao on: the CA is the ca.crt of the Secret named in the values, mounted read-only where the config reads it", spec(&["-f", &openbao_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-orchestrator"); all_in(sec, &["^        - name: openbao-ca$", r#"^            secretName: "openbao-ca"$"#, "^              - key: ca.crt$", "^                path: ca.crt$", "^              mountPath: /run/secrets/openbao-ca$"]) });
    plan.check(
        "openbao on: no Secret object and no secret-named literal in the render",
        spec(&["-f", &openbao_values]),
        |out| Ok(lacks(out, "^kind: Secret$")? && lacks(out, r#"hvs\."#)?),
    );
    plan.require(spec(&[
        "-f",
        &openbao_values,
        "--set",
        "orchestrator.secrets.openbao.caSecret=",
        "--set",
        "orchestrator.secrets.openbao.mount=kv/orch",
    ]));
    plan.check("openbao on without a CA: no caFile, no CA volume or mount; the mount is the one in the values", spec(&["-f", &openbao_values, "--set", "orchestrator.secrets.openbao.caSecret=", "--set", "orchestrator.secrets.openbao.mount=kv/orch"]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(lacks(cfg, "caFile")? && lacks(out, "openbao-ca")? && has(cfg, r#"^    mount: "kv/orch"$"#)?) });
    plan.require(spec(&[
        "-f",
        &openbao_values,
        "--set",
        "orchestrator.secrets.store=postgres",
        "--set",
        "orchestrator.secrets.openbao.address=",
        "--set",
        "orchestrator.secrets.openbao.tokenProperty=",
        "--set",
        "orchestrator.secrets.openbao.caSecret=",
    ]));
    plan.check(
        "openbao values cleared with the store postgres: the render is the default's",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.store=postgres",
            "--set",
            "orchestrator.secrets.openbao.address=",
            "--set",
            "orchestrator.secrets.openbao.tokenProperty=",
            "--set",
            "orchestrator.secrets.openbao.caSecret=",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "openbao")
        },
    );
    plan.refuses(
        "refused: an unknown secret store",
        spec(&["--set", "orchestrator.secrets.store=consul"]),
    );
    plan.refuses(
        "refused: an unknown secret store, a boolean",
        spec(&["--set", "orchestrator.secrets.store=true"]),
    );
    plan.refuses(
        "refused: openbao without an address",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.address=",
        ]),
    );
    plan.refuses(
        "refused: openbao without a token property",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.tokenProperty=",
        ]),
    );
    plan.refuses(
        "refused: an openbao address that is not https",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.address=http://bao.example.svc:8200",
        ]),
    );
    plan.refuses(
        "refused: an openbao address with a credential",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.address=https://user:pw@bao.example.svc",
        ]),
    );
    plan.refuses(
        "refused: an openbao address with a query",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.address=https://bao.example.svc/?x=y",
        ]),
    );
    plan.refuses(
        "refused: an openbao token property given as a number (a value is never a reference)",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.tokenProperty=12",
        ]),
    );
    plan.refuses(
        "refused: an openbao mount with a leading slash",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.mount=/secret",
        ]),
    );
    plan.refuses(
        "refused: an openbao mount with a dot name",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.mount=a/../b",
        ]),
    );
    plan.refuses(
        "refused: an openbao CA secret that is not a name",
        spec(&[
            "-f",
            &openbao_values,
            "--set",
            "orchestrator.secrets.openbao.caSecret=My CA",
        ]),
    );
    plan.refuses(
        "refused: openbao together with userSecrets (two stores for one question)",
        spec(&[
            "-f",
            &openbao_values,
            "-f",
            &file("tests/user-secrets.values.yaml"),
        ]),
    );
    plan.refuses(
        "refused: openbao values set while the store is postgres (they would be ignored)",
        spec(&[
            "--set",
            "orchestrator.secrets.openbao.address=https://bao.example.svc:8200",
        ]),
    );
}
