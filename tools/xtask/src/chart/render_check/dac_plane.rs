//! A person's own coder on dac-plane.

use super::text::{all_in, awk_out, config_of, doc, has, lacks, plain_secret_in_config, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let prov_values = file("tests/provisioner.values.yaml");
    let dac_values = file("tests/dac-plane.values.yaml");
    let dacp_values = file("tests/dac-plane-property.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "dac-plane off by default: the config has no dacPlaneProvisioner key at all",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "dacPlaneProvisioner")
        },
    );
    plan.check(
        "dac-plane off by default: nothing of it is in the render",
        spec(&[]),
        |out| lacks(out, "dac-plane|dac_plane|dacPlane"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.dacPlaneProvisioner.surfaceUrl is empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    r#""""#,
                    &awk_out(
                        "/^  dacPlaneProvisioner:/{p=1} p && /^    surfaceUrl:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &dac_values]));
    plan.check(
        "dac-plane on: the origins, the UUIDs, the role, the bounds are the values'",
        spec(&["-f", &dac_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^dacPlaneProvisioner:$",
                    r#"^  surfaceUrl: "https://surface.dac-plane.example"$"#,
                    r#"^  a2aUrl: "https://a2a.dac-plane.example"$"#,
                    r#"^  tenantId: "11111111-1111-4111-8111-111111111111"$"#,
                    r#"^  runtimeProviderId: "22222222-2222-4222-8222-222222222222"$"#,
                    r#"^  environmentProviderId: "33333333-3333-4333-8333-333333333333"$"#,
                    r#"^  role: "Write and review code for the person who asked."$"#,
                    r#"^  instructions: "Keep changes small."$"#,
                    "^  requestTimeoutSecs: 5$",
                    "^  readyTimeoutSecs: 120$",
                ],
            )
        },
    );
    plan.check("dac-plane on: the bearer and the CA are absolute files at the fixed mounts, no owners key (dac-plane alone: all owners)", spec(&["-f", &dac_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  bearerTokenFile: /run/secrets/dac-plane-bearer/token$", "^  caFile: /run/secrets/dac-plane-ca/ca.crt$"]) });
    plan.check(
        "dac-plane on, alone: no owners key",
        spec(&["-f", &dac_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "owners:")
        },
    );
    plan.check(
        "dac-plane on: the bearer is never a value in the ConfigMap or the render",
        spec(&["-f", &dac_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(!grep(&["-Eqi"], "bearer(Token)?: [^ ]", cfg)?.0 && lacks(out, "^kind: Secret$")?)
        },
    );
    plan.check("dac-plane on: the bearer and the CA are mounted read-only from the Secrets of the values, as directories (no subPath)", spec(&["-f", &dac_values]), |out| all_in(out, &["^            - name: dac-plane-bearer$", "^              mountPath: /run/secrets/dac-plane-bearer$", "^            - name: dac-plane-ca$", "^              mountPath: /run/secrets/dac-plane-ca$", r#"^            secretName: "dac-plane-bearer"$"#, r#"^            secretName: "dac-plane-ca"$"#, "^                path: token$", "^                path: ca.crt$"]));
    plan.check(
        "dac-plane on: no AWS property is asked for the bearer when an existing Secret is named",
        spec(&["-f", &dac_values]),
        |out| lacks(out, "dac-plane-bearer-token|dac_plane"),
    );
    plan.check(
        "dac-plane on: every secret key of the configuration is still a reference",
        spec(&["-f", &dac_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check("dac-plane on: no NetworkPolicy rule for the origins (the orchestrator's egress is not restricted)", spec(&["-f", &dac_values]), |out| { let sec = &doc(out, "NetworkPolicy", ""); lacks(sec, "dac-plane") });
    plan.require(spec(&["-f", &dac_values, "-f", &dacp_values]));
    plan.check("dac-plane with the bearer from the AWS property: the file is the orchestrator Secret's key", spec(&["-f", &dac_values, "-f", &dacp_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  bearerTokenFile: /run/secrets/orchestrator/dac-plane-bearer-token$"]) });
    plan.check(
        "dac-plane with the bearer from the AWS property: no caFile",
        spec(&["-f", &dac_values, "-f", &dacp_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "caFile")
        },
    );
    plan.check("dac-plane with the bearer from the AWS property: the ExternalSecret reads it and the Deployment mounts it as a file", spec(&["-f", &dac_values, "-f", &dacp_values]), |out| all_in(out, &["^    - secretKey: dac-plane-bearer-token$", "^        property: dac_plane_bearer_token$", "^              - key: dac-plane-bearer-token$", "^                path: dac-plane-bearer-token$"]));
    plan.check(
        "dac-plane with the bearer from the AWS property: no volume of its own",
        spec(&["-f", &dac_values, "-f", &dacp_values]),
        |out| lacks(out, "name: dac-plane-"),
    );
    plan.require(spec(&[
        "-f",
        &dac_values,
        "--set",
        "orchestrator.dacPlaneProvisioner.owners={0123456789abcdef01234567}",
    ]));
    plan.check(
        "dac-plane with owners: the key is written",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.owners={0123456789abcdef01234567}",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["^  owners:$", r#"^    - "0123456789abcdef01234567"$"#],
            )
        },
    );
    plan.refused_says(
        "orchestrator.dacPlaneProvisioner.a2aUrl",
        "dac-plane with no a2aUrl",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.a2aUrl=",
        ]),
    );
    plan.refused_says(
        "orchestrator.dacPlaneProvisioner.tenantId",
        "dac-plane with no tenantId",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.tenantId=",
        ]),
    );
    plan.refused_says(
        "orchestrator.dacPlaneProvisioner.runtimeProviderId",
        "dac-plane with no runtimeProviderId",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.runtimeProviderId=",
        ]),
    );
    plan.refused_says(
        "orchestrator.dacPlaneProvisioner.environmentProviderId",
        "dac-plane with no environmentProviderId",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.environmentProviderId=",
        ]),
    );
    plan.refused_says(
        "orchestrator.dacPlaneProvisioner.role",
        "dac-plane with no role",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.role=",
        ]),
    );
    plan.refused_says(
        "must be an https URL",
        "a dac-plane surfaceUrl that is not https",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.surfaceUrl=http://surface.dac-plane.example",
        ]),
    );
    plan.refused_says(
        "must be an https URL",
        "a dac-plane a2aUrl with a credential",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.a2aUrl=https://u:p@a2a.dac-plane.example",
        ]),
    );
    plan.refused_says(
        "must be a UUID",
        "a dac-plane tenantId that is not a UUID",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.tenantId=tenant",
        ]),
    );
    plan.refused_says(
        "needs auth.mode: jwt",
        "dac-plane with auth.mode jwt_or_edge",
        spec(&["-f", &dac_values, "--set", "auth.mode=jwt_or_edge"]),
    );
    plan.refused_says(
        "needs auth.userClaim: sub",
        "dac-plane keyed by e-mail",
        spec(&["-f", &dac_values, "--set", "auth.userClaim=email"]),
    );
    plan.refused_says(
        "whose id or alias is coder",
        "dac-plane with no coder agent",
        spec(&["-f", &dac_values, "--set", "agents[0].id=other"]),
    );
    plan.refused_says(
        "needs exactly one of existingSecret",
        "dac-plane with no bearer source",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.bearerToken.existingSecret=",
        ]),
    );
    plan.refused_says(
        "needs exactly one of existingSecret",
        "dac-plane with two bearer sources",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.bearerToken.property=p",
        ]),
    );
    plan.refused_says(
        "needs externalSecrets.enabled",
        "dac-plane bearer property without ExternalSecrets",
        spec(&[
            "-f",
            &dac_values,
            "-f",
            &dacp_values,
            "--set",
            "externalSecrets.enabled=false",
        ]),
    );
    plan.refused_says(
        "must be a DNS-1123 name",
        "a dac-plane bearer Secret that is not a DNS name",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.bearerToken.existingSecret=Not_A_Name",
        ]),
    );
    plan.refused_says(
        "must be a key of the Secret",
        "a dac-plane bearer key with a slash",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.bearerToken.key=a/b",
        ]),
    );
    plan.refused_says(
        "must be 24 lowercase hex digits",
        "a dac-plane owner that is not an owner key",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.owners={someone}",
        ]),
    );
    plan.refused_says(
        "must be a whole number of seconds",
        "a dac-plane timeout of 0",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.readyTimeoutSecs=0",
        ]),
    );
    plan.refused_says(
        "surfaceUrl is empty but other keys are set",
        "dac-plane keys with no surfaceUrl",
        spec(&[
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.surfaceUrl=",
        ]),
    );
    plan.refused_says(
        "owners is required when orchestrator.provisioner is on too",
        "both provisioners with no dac-plane owners",
        spec(&["-f", &prov_values, "-f", &dac_values]),
    );
    plan.runs(
        "dac-plane with the platform provisioner and owners renders both keys",
        vec![spec(&[
            "-f",
            &prov_values,
            "-f",
            &dac_values,
            "--set",
            "orchestrator.dacPlaneProvisioner.owners={0123456789abcdef01234567}",
        ])],
        |r| has(&r[0].out, r"^    dacPlaneProvisioner:$"),
    );
}
