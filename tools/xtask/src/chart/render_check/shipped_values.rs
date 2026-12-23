//! The shipped values.yaml, signing clients and follow roles.

use anyhow::Result;

use super::text::{all_in, awk_out, config_of, has, lacks, read};
use super::{Chart, Plan};
use super::{bare, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bff_values = file("tests/bff-only.values.yaml");
    let signing_values = file("tests/signing.values.yaml");
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml leaves the deployment's own values empty (host, issuer, model)",
            move || {
                let values = read(&values)?;
                Ok(has(&values, r#"^host: ""$"#)?
                    && has(&values, r#"^  issuer: ""$"#)?
                    && has(&values, r#"^  baseUrl: ""$"#)?)
            },
        );
    }
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml has no value that looks like a secret",
            move || {
                let values = read(&values)?;
                lacks(
                    &values,
                    "(ghp_|github_pat_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16})",
                )
            },
        );
    }
    {
        let values = file("values.yaml");
        plan.plain("values.yaml has no latest tag", move || {
            let values = read(&values)?;
            lacks(&values, r#"tag: "?latest"#)
        });
    }
    // Off by default: the render has none of the three keys. With the values, each is written once under its section, as the
    // orchestrator reads it (`auth.signingClients`, `server.publicOrigin`, `server.minClientVersion`). A list of clients with no origin
    // is refused by the render, as the orchestrator refuses to start.
    plan.require(spec(&[]));
    plan.check(
        "signing: off by default, no signingClients, publicOrigin or minClientVersion key",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "signingClients|publicOrigin:|minClientVersion")
        },
    );
    plan.require(spec(&["-f", &signing_values]));
    plan.check(
        "signing: server.publicOrigin and minClientVersion are written, quoted",
        spec(&["-f", &signing_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^  publicOrigin: "https://api\.another\.camer\.digital"$"#,
                    r#"^  minClientVersion: "4\.0\.0"$"#,
                ],
            )
        },
    );
    plan.check("signing: auth.signingClients lists phone, desktop and web in order", spec(&["-f", &signing_values]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(grep(&["-Fqx"], r#"    - "phone"    - "desktop"    - "web""#, &awk_out(r#"/^  signingClients:$/{f=1;next} f&&/^    - /{printf "%s", $0; next} f{exit}"#, cfg)?)?.0) });
    plan.check(
        "signing: the keys are under their own sections",
        spec(&["-f", &signing_values]),
        |out| signing_sections(&config_of(out, "config.yaml")),
    );
    plan.runs(
        "signing: an origin with no client is written alone",
        vec![bare(
            "x",
            "x",
            &["--set", "server.publicOrigin=https://api.example.com"],
        )],
        |r| {
            Ok(grep(
                &["-Fq"],
                r#"publicOrigin: "https://api.example.com""#,
                &r[0].out,
            )?
            .0)
        },
    );
    plan.refused_says(
        "auth.signingClients needs server.publicOrigin",
        "signing: clients without an origin",
        spec(&["--set", "auth.signingClients={phone}"]),
    );
    plan.refused_says(
        "server.publicOrigin must be an https origin in its normal form",
        "signing: an origin with a trailing slash",
        spec(&["--set", "server.publicOrigin=https://api.example.com/"]),
    );
    plan.refused_says(
        "server.publicOrigin must be an https origin in its normal form",
        "signing: an http origin",
        spec(&["--set", "server.publicOrigin=http://api.example.com"]),
    );
    plan.refused_says(
        "server.minClientVersion must be one to four dotted numbers",
        "signing: a version that is not dotted numbers",
        spec(&["--set-string", "server.minClientVersion=v4"]),
    );
    plan.refused_says(
        "lists a client more than once",
        "signing: a client twice",
        spec(&[
            "--set",
            "server.publicOrigin=https://api.example.com",
            "--set",
            "auth.signingClients={phone,phone}",
        ]),
    );
    // Off by default: the render has no `followRoles` key and the orchestrator's own 168 hours apply. With a value it is written once,
    // under `auth`, as a whole number. A value outside 1 to 720, one that is not a whole number and `auth.mode: edge` are refused.
    plan.require(spec(&[]));
    plan.check(
        "followRoles: off by default, no followRoles key",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "followRoles|maxAgeHours")
        },
    );
    plan.require(spec(&["--set", "auth.followRoles.maxAgeHours=48"]));
    plan.check(
        "followRoles: maxAgeHours is written under auth as a number",
        spec(&["--set", "auth.followRoles.maxAgeHours=48"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(grep(
                &["-qx"],
                "auth:",
                &awk_out("/^[a-z]/{s=$0} /^  followRoles:$/{print s}", cfg)?,
            )?
            .0 && grep(&["-Fqx"], "    maxAgeHours: 48", cfg)?.0)
        },
    );
    plan.require(spec(&["--set", "auth.followRoles.maxAgeHours=720"]));
    plan.check(
        "followRoles: the top of the range, 720, is written",
        spec(&["--set", "auth.followRoles.maxAgeHours=720"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^    maxAgeHours: 720$")
        },
    );
    plan.refused_says(
        "must be 1 to 720 hours",
        "followRoles: 721 hours",
        spec(&["--set", "auth.followRoles.maxAgeHours=721"]),
    );
    plan.refused_says(
        "must be null or a whole number of hours",
        "followRoles: zero hours",
        spec(&["--set", "auth.followRoles.maxAgeHours=0"]),
    );
    plan.refused_says(
        "must be null or a whole number of hours",
        "followRoles: a fraction",
        spec(&["--set", "auth.followRoles.maxAgeHours=1.5"]),
    );
    plan.refused_says(
        "must be null or a whole number of hours",
        "followRoles: text",
        spec(&["--set-string", "auth.followRoles.maxAgeHours=soon"]),
    );
    plan.refused_says(
        "auth.followRoles needs a mode that reads tokens",
        "followRoles: with auth.mode edge",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &file("tests/edge-stamp.values.yaml"),
            "--set",
            "auth.mode=edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
            "--set",
            "auth.followRoles.maxAgeHours=24",
        ]),
    );
}

/// The signing keys of the configuration are under `server:` and `auth:`.
fn signing_sections(cfg: &str) -> Result<bool> {
    let under = |keys: &str| {
        let program = format!("/^[a-z]/{{s=$0}} {keys}{{print s}}");
        awk_out(&program, cfg)
    };
    let server = under("/publicOrigin:|minClientVersion:/")?;
    Ok(!grep(&["-vqx"], "server:", &server)?.0
        && grep(&["-qx"], "auth:", &under("/signingClients:/")?)?.0)
}
