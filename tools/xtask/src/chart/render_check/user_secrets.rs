//! The keys of the stored secrets (ADR 0046, slice 3): `orchestrator.userSecrets`, off by default.
//!
//! Off: no key is asked of the AWS secret and the configuration has no `secrets` section, so an image
//! built before the section reads the render (an ExternalSecret that asks for a property the AWS
//! secret lacks stops the whole Secret syncing, which is why turning it on is the owner's step, after
//! adding the property). On: the property as a file in the orchestrator's Secret, mounted, and named
//! in `secrets.pg.keys`.

use anyhow::{Context, Result};

use super::migrate::{mig_config, mig_job};
use super::text::{
    all_in, awk_out, config_of, count, doc, has, lacks, literal_secret_env, matching,
    plain_secret_in_config,
};
use super::{Chart, Plan};
use super::{again, diff, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let us_values = file("tests/user-secrets.values.yaml");
    let us_rotation = file("tests/user-secrets-rotation.values.yaml");
    plan.require(spec(&[]));
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.userSecrets.enabled is false by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(awk_out(
                    r#"/^  userSecrets:/{m=1} m && /^    enabled:/{print $2; exit}"#,
                    &values,
                )?
                .lines()
                .any(|l| l == "false"))
            },
        );
    }
    plan.check(
        "user secrets off (default): the configuration has no secrets section",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^secrets:")
        },
    );
    plan.check("user secrets off (default): no property, file, mount or key id of it anywhere in the render", spec(&[]), |out| { lacks(out, r#"user_secrets_key|user-secrets-key|secrets\.pg"#) });
    plan.require(spec(&["-f", &us_values]));
    plan.check("user secrets on: the configuration names the sealed Postgres store with its key as a { file } reference and current", spec(&["-f", &us_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^secrets:$", "^  store: pg$", "^  pg:$", r#"^      - id: "k1"$"#, r#"^        key: \{ file: /run/secrets/orchestrator/user-secrets-key-k1 \}$"#, r#"^    current: "k1"$"#]) });
    plan.check(
        "user secrets on: no key is written in the configuration, only a file reference",
        spec(&["-f", &us_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^        key: [^{]")
        },
    );
    plan.check(
        "user secrets on: every secret key of the configuration is still a reference",
        spec(&["-f", &us_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.runs("user secrets on: the configuration gains the seven lines of the secrets section and loses none", vec![spec(&[]), spec(&["-f", &us_values])], |r| { let lines = diff(&config_of(&r[0].out, "config.yaml"), &config_of(&r[1].out, "config.yaml"))?; Ok(matching(&lines, "^>")? == 7 && matching(&lines, "^<")? == 0) });
    plan.check("user secrets on: the orchestrator's ExternalSecret reads user_secrets_key as user-secrets-key-k1, beside the thread tools' key", spec(&["-f", &us_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); all_in(sec, &["^    - secretKey: user-secrets-key-k1$", "^        property: user_secrets_key$", "^        property: thread_tools_secret$"]) });
    plan.check(
        "user secrets on: the orchestrator mounts it as a file (path user-secrets-key-k1)",
        spec(&["-f", &us_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^              - key: user-secrets-key-k1$",
                    "^                path: user-secrets-key-k1$",
                ],
            )
        },
    );
    plan.runs(
        "user secrets on: the pod restarts on both checksums (the keys are read once, at startup)",
        vec![spec(&[]), spec(&["-f", &us_values])],
        |r| {
            count(
                &diff(&checksums_of(&r[0].out)?, &checksums_of(&r[1].out)?)?,
                "^>",
                2,
            )
        },
    );
    plan.runs(
        "user secrets on: the chat agent's ExternalSecret is the default one, byte for byte",
        vec![spec(&["-f", &us_values]), spec(&[])],
        |r| {
            Ok(doc(&r[0].out, "ExternalSecret", "another-agentic-chat")
                == doc(&r[1].out, "ExternalSecret", "another-agentic-chat"))
        },
    );
    plan.runs(
        "user secrets on: oauth2-proxy's ExternalSecret is the default one, byte for byte",
        vec![spec(&["-f", &us_values]), spec(&[])],
        |r| {
            Ok(
                doc(&r[0].out, "ExternalSecret", "another-agentic-oauth2-proxy")
                    == doc(&r[1].out, "ExternalSecret", "another-agentic-oauth2-proxy"),
            )
        },
    );
    plan.check(
        "user secrets on: no Secret object, no secret-named literal, still production and jwt",
        spec(&["-f", &us_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(out, "^kind: Secret$")?
                && has(cfg, "^  environment: production$")?
                && has(cfg, "^  mode: jwt$")?)
        },
    );
    plan.check(
        "user secrets on: no secret-named environment variable has a literal value",
        spec(&["-f", &us_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check("user secrets on: no token-looking value in the render", spec(&["-f", &us_values]), |out| { lacks(out, "(ghp_|github_pat_|gho_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16}|xox[bp]-|eyJ[A-Za-z0-9_-]{20})") });
    {
        let (one, two) = (us_values.clone(), us_rotation.clone());
        plan.plain("user secrets on: the values file the checks layer holds no key (the property name only)", move || { for path in [one, two] { let values = std::fs::read_to_string(&path).with_context(|| format!("read {path}"))?; if has(&values, "[0-9a-fA-F]{64}")? { return Ok(false); } } Ok(true) });
    }
    // The middle of a rotation: two keys, the second current, each from its own property.
    plan.require(spec(&["-f", &us_values, "-f", &us_rotation]));
    plan.check(
        "user secrets, two keys: both are listed in order and the second is current",
        spec(&["-f", &us_values, "-f", &us_rotation]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^      - id: "k1"$"#,
                    r#"^        key: \{ file: /run/secrets/orchestrator/user-secrets-key-k1 \}$"#,
                    r#"^      - id: "k2"$"#,
                    r#"^        key: \{ file: /run/secrets/orchestrator/user-secrets-key-k2 \}$"#,
                    r#"^    current: "k2"$"#,
                ],
            )
        },
    );
    plan.check(
        "user secrets, two keys: each is read from its own property",
        spec(&["-f", &us_values, "-f", &us_rotation]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^    - secretKey: user-secrets-key-k1$",
                    "^        property: user_secrets_key$",
                    "^    - secretKey: user-secrets-key-k2$",
                    "^        property: user_secrets_key_2$",
                ],
            )
        },
    );
    plan.check(
        "user secrets, two keys: both are mounted as files",
        spec(&["-f", &us_values, "-f", &us_rotation]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^                path: user-secrets-key-k1$",
                    "^                path: user-secrets-key-k2$",
                ],
            )
        },
    );
    plan.require(spec(&["-f", &us_values, "--set-json", r#"orchestrator.userSecrets.keys=[{"id":"k1","property":"p1"},{"id":"2026-10.b_c","property":"p2"}]"#, "--set", "orchestrator.userSecrets.current=2026-10.b_c"]));
    plan.check("user secrets: an id of the whole alphabet (digits, dot, underscore, dash) is written quoted, as text", spec(&["-f", &us_values, "--set-json", r#"orchestrator.userSecrets.keys=[{"id":"k1","property":"p1"},{"id":"2026-10.b_c","property":"p2"}]"#, "--set", "orchestrator.userSecrets.current=2026-10.b_c"]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^      - id: "2026-10.b_c"$"#) });
    plan.require(spec(&[
        "--set",
        "orchestrator.userSecrets.enabled=true",
        "--set-json",
        r#"orchestrator.userSecrets.keys=[{"id":"k1","property":"other_key_property"}]"#,
    ]));
    plan.check(
        "user secrets: the AWS property is a value",
        spec(&[
            "--set",
            "orchestrator.userSecrets.enabled=true",
            "--set-json",
            r#"orchestrator.userSecrets.keys=[{"id":"k1","property":"other_key_property"}]"#,
        ]),
        |out| has(out, "property: other_key_property$"),
    );
    plan.require(spec(&[]));
    plan.runs(
        "user secrets: turning it off again gives back the default render, byte for byte",
        vec![spec(&[]), again(spec(&[]))],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: user secrets on with no key",
        spec(&[
            "--set",
            "orchestrator.userSecrets.enabled=true",
            "--set-json",
            "orchestrator.userSecrets.keys=[]",
        ]),
    );
    plan.refuses(
        "refused: user secrets with a current key that is not one of the keys",
        spec(&[
            "-f",
            &us_values,
            "--set",
            "orchestrator.userSecrets.current=k9",
        ]),
    );
    plan.refuses(
        "refused: user secrets with no current key",
        spec(&[
            "-f",
            &us_values,
            "--set",
            "orchestrator.userSecrets.current=",
        ]),
    );
    plan.refuses("refused: user secrets with a key id used twice", spec(&["-f", &us_values, "--set-json", r#"orchestrator.userSecrets.keys=[{"id":"k1","property":"p1"},{"id":"k1","property":"p2"}]"#]));
    plan.refuses(
        "refused: user secrets with a key id of another alphabet (a space)",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!("orchestrator.userSecrets.keys={}", one_key("k 1", "p1")),
            "--set",
            "orchestrator.userSecrets.current=k 1",
        ]),
    );
    plan.refuses(
        "refused: user secrets with a key id of another alphabet (a slash)",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!("orchestrator.userSecrets.keys={}", one_key("k/1", "p1")),
            "--set",
            "orchestrator.userSecrets.current=k/1",
        ]),
    );
    plan.refuses(
        "refused: user secrets with an empty key id",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!("orchestrator.userSecrets.keys={}", one_key("", "p1")),
            "--set",
            "orchestrator.userSecrets.current=",
        ]),
    );
    plan.refuses(
        "refused: user secrets with a key id over 64 characters",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!(
                "orchestrator.userSecrets.keys={}",
                one_key(&"x".repeat(65), "p1")
            ),
            "--set",
            &format!("orchestrator.userSecrets.current={}", "x".repeat(65)),
        ]),
    );
    plan.refuses(
        "refused: user secrets with a key that names no AWS property",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!("orchestrator.userSecrets.keys={}", one_key("k1", "")),
        ]),
    );
    plan.refuses("refused: user secrets with two keys read from one AWS property (two ids, one key: a rotation that rotates nothing)", spec(&["-f", &us_values, "--set-json", r#"orchestrator.userSecrets.keys=[{"id":"k1","property":"p"},{"id":"k2","property":"p"}]"#]));
    plan.refuses(
        "refused: user secrets with more than sixteen keys",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!("orchestrator.userSecrets.keys={}", many_keys(17)),
            "--set",
            "orchestrator.userSecrets.current=x1",
        ]),
    );
    plan.accepts(
        "user secrets with sixteen keys",
        spec(&[
            "-f",
            &us_values,
            "--set-json",
            &format!("orchestrator.userSecrets.keys={}", many_keys(16)),
            "--set",
            "orchestrator.userSecrets.current=x16",
        ]),
    );
    plan.refuses(
        "refused: orchestrator.userSecrets.enabled as a string",
        spec(&["--set-string", "orchestrator.userSecrets.enabled=false"]),
    );
    plan.refuses(
        "refused: orchestrator.userSecrets.keys as a string",
        spec(&[
            "-f",
            &us_values,
            "--set-string",
            "orchestrator.userSecrets.keys=k1",
        ]),
    );
    plan.accepts("user secrets on with ExternalSecrets off needs no property name (the Secrets are the deployment's)", spec(&["-f", &us_values, "--set", "externalSecrets.enabled=false", "--set-json", &format!("orchestrator.userSecrets.keys={}", one_key("k1", ""))]));
    // The migration Job (ADR 0058) is built from the orchestrator's configuration, and mounts the two S3 credentials and nothing else: with both on, its
    // configuration must not name the key files of `secrets`, which it does not mount. The orchestrator's own configuration keeps them.
    with_the_migration_job(plan, &file);
}

/// The orchestrator's checksums of its configuration and secrets.
fn checksums_of(render: &str) -> Result<String> {
    let deployment = doc(render, "Deployment", "another-agentic-orchestrator");
    Ok(grep(&["-E"], "checksum/(config|secrets):", &deployment)?.1)
}

fn one_key(id: &str, property: &str) -> String {
    format!(r#"[{{"id":"{id}","property":"{property}"}}]"#)
}

/// `n` keys, `x1` to `x<n>`, each from a property of its own.
fn many_keys(n: usize) -> String {
    let keys: Vec<String> = (1..=n)
        .map(|n| format!(r#"{{"id":"x{n}","property":"p{n}"}}"#))
        .collect();
    format!("[{}]", keys.join(","))
}

/// The migration Job (ADR 0058) is built from the orchestrator's configuration, and mounts the two
/// S3 credentials and nothing else: with both on, its configuration must not name the key files of
/// `secrets`, which it does not mount. The orchestrator's own configuration keeps them.
fn with_the_migration_job(plan: &mut Plan, file: &dyn Fn(&str) -> String) {
    let rf = file("tests/rustfs.values.yaml");
    let mg = file("tests/migrate.values.yaml");
    let mb = file("tests/migrate-before.values.yaml");
    let us = file("tests/user-secrets.values.yaml");
    let rotation = file("tests/user-secrets-rotation.values.yaml");
    for label in ["after the switch", "before the switch"] {
        let mut args: Vec<&str> = if label == "after the switch" {
            vec!["-f", &rf, "-f", &mg]
        } else {
            vec!["-f", &mb]
        };
        args.extend(["-f", &us, "-f", &rotation]);
        plan.read(spec(&args), move |s, out| {
            let cfg = &config_of(out, "config.yaml");
            let jcfg = &mig_config(out)?;
            let job = &mig_job(out);
            s.check(
                &format!("user secrets and the migration Job ({label}): the orchestrator's configuration names the keys"),
                all_in(cfg, &["^secrets:$", r#"^      - id: "k1"$"#, r#"^      - id: "k2"$"#])?,
            );
            s.check(
                &format!("user secrets and the migration Job ({label}): the Job's configuration has no secrets section and names no key file of it"),
                !jcfg.is_empty() && lacks(jcfg, "^secrets:")? && lacks(jcfg, r"user-secrets-key|secrets\.pg")?,
            );
            s.check(
                &format!("user secrets and the migration Job ({label}): the Job still has its own configuration (the bucket) and mounts no key of the secrets"),
                has(jcfg, "^  store: s3$")? && lacks(job, "user-secrets-key")?,
            );
            Ok(())
        });
    }
}
