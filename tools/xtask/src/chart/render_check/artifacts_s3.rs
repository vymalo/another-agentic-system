//! Artifacts in S3, and RustFS (ADR 0032, amended 2026-10-09): `orchestrator.artifacts.store`,
//! `rustfs.enabled`, fs and off by default.

use super::text::{
    all_in, config_of, count, doc, has, images_ok, lacks, literal_secret_env,
    plain_secret_in_config, same_property, secrets_checksum,
};
use super::{Chart, Plan};
use super::{grep, spec};
use crate::util::Exit;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let rf_values = file("tests/rustfs.values.yaml");
    let br_values = file("tests/browser.values.yaml");
    let ws_values = file("tests/web-search.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "artifacts fs by default: no RustFS and no S3 key anywhere, the volume is rendered",
        spec(&[]),
        |out| {
            Ok(lacks(out, "rustfs|artifacts-s3|artifacts_s3")?
                && has(out, "^  name: another-agentic-artifacts$")?)
        },
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.artifacts.store=s3",
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        "--set",
        "orchestrator.artifacts.s3.prefix=prod/agentic",
    ]));
    plan.check(
        "s3: the configuration names the bucket, the region, the endpoint and the prefix",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
            "--set",
            "orchestrator.artifacts.s3.prefix=prod/agentic",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  store: s3$",
                    r#"^    bucket: "agentic-files"$"#,
                    r#"^    region: "us-east-1"$"#,
                    r#"^    endpoint: "https://s3.example.org"$"#,
                    r#"^    prefix: "prod/agentic"$"#,
                    "^    timeoutSecs: 60$",
                ],
            )
        },
    );
    plan.check("s3: the credentials are files of the orchestrator's Secret", spec(&["--set", "orchestrator.artifacts.store=s3", "--set", "orchestrator.artifacts.s3.bucket=agentic-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.s3.prefix=prod/agentic"]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &[r#"^    accessKeyId: \{ file: /run/secrets/orchestrator/artifacts-s3-access-key-id \}$"#, r#"^    secretAccessKey: \{ file: /run/secrets/orchestrator/artifacts-s3-secret-access-key \}$"#]) });
    plan.check(
        "s3: every secret key of the configuration is still a reference",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
            "--set",
            "orchestrator.artifacts.s3.prefix=prod/agentic",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "s3: no directory store and no volume for it",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
            "--set",
            "orchestrator.artifacts.s3.prefix=prod/agentic",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(cfg, r#"fs: \{ root:"#)?
                && lacks(
                    out,
                    "another-agentic-artifacts|mountPath: /var/lib/orchestrator/artifacts",
                )?)
        },
    );
    plan.check(
        "s3: the orchestrator mounts the two keys",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
            "--set",
            "orchestrator.artifacts.s3.prefix=prod/agentic",
        ]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "path: artifacts-s3-secret-access-key$",
            )
        },
    );
    plan.check(
        "s3: the orchestrator's ExternalSecret reads the two AWS properties",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
            "--set",
            "orchestrator.artifacts.s3.prefix=prod/agentic",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "secretKey: artifacts-s3-access-key-id$",
                    "property: artifacts_s3_access_key_id$",
                    "secretKey: artifacts-s3-secret-access-key$",
                    "property: artifacts_s3_secret_access_key$",
                ],
            )
        },
    );
    plan.check(
        "s3 on another server: no RustFS",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic-files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
            "--set",
            "orchestrator.artifacts.s3.prefix=prod/agentic",
        ]),
        |out| lacks(out, "rustfs"),
    );
    plan.require(spec(&["-f", &rf_values]));
    plan.check("RustFS on: a StatefulSet, a Service, a hook Job, an ExternalSecret and a NetworkPolicy of its own, still no Secret", spec(&["-f", &rf_values]), |out| { Ok(has(out, "^kind: StatefulSet$")? && has(out, "^kind: Job$")? && lacks(out, "^kind: Secret$")? && count(out, "^kind: ExternalSecret$", 5)? && count(out, "^kind: NetworkPolicy$", 6)?) });
    plan.check("RustFS on: the configuration is its Service and its bucket, in the path (no virtual host)", spec(&["-f", &rf_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &[r#"^    bucket: "artifacts"$"#, r#"^    endpoint: "http://another-agentic-rustfs\.another-agentic-system\.svc:9000"$"#]) });
    plan.read(spec(&["-f", &rf_values]), |s, out| { s.check("RustFS on: every image is ours by commit or a tag with a digest, RustFS by tag and digest", grep(&["-Fq"], &format!("image: \"{RUSTFS_IMAGE}\""), out)?.0);
// The shell runs `images_ok` after `&&`, outside the check: an unpinned image stops it.
if !images_ok(out)? { return Err(Exit(1).into()); }
Ok(()) });
    plan.check(
        "RustFS on: no secret-named variable has a literal value",
        spec(&["-f", &rf_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check("RustFS on: one replica, uid 10001 with the volume's group, non-root, RuntimeDefault, no service account token", spec(&["-f", &rf_values]), |out| { let sec = &doc(out, "StatefulSet", "another-agentic-rustfs"); all_in(sec, &["^  replicas: 1$", "runAsUser: 10001$", "fsGroup: 10001$", "runAsNonRoot: true$", "type: RuntimeDefault$", "automountServiceAccountToken: false$"]) });
    plan.check(
        "RustFS on: read-only root, no escalation, every capability dropped",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "StatefulSet", "another-agentic-rustfs");
            all_in(
                sec,
                &[
                    "readOnlyRootFilesystem: true$",
                    "allowPrivilegeEscalation: false$",
                    r#"drop: \["ALL"\]$"#,
                ],
            )
        },
    );
    plan.check(
        "RustFS on: S3 on 9000, the console off, logs on stdout, the version check sent nowhere",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "StatefulSet", "another-agentic-rustfs");
            all_in(
                sec,
                &[
                    "containerPort: 9000$",
                    "name: RUSTFS_CONSOLE_ENABLE$",
                    r#"value: "false"$"#,
                    "name: RUSTFS_OBS_LOG_DIRECTORY$",
                    "value: http://127.0.0.1:9$",
                ],
            )
        },
    );
    plan.check(
        "RustFS on: its credentials come from its own Secret",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "StatefulSet", "another-agentic-rustfs");
            all_in(
                sec,
                &[
                    "key: RUSTFS_ACCESS_KEY$",
                    "key: RUSTFS_SECRET_KEY$",
                    "name: another-agentic-rustfs$",
                ],
            )
        },
    );
    plan.check(
        "RustFS on: startup and liveness on /health/live, readiness on /health/ready",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "StatefulSet", "another-agentic-rustfs");
            all_in(sec, &["path: /health/live$", "path: /health/ready$"])
        },
    );
    plan.check(
        "RustFS on: its objects on a longhorn claim of 10Gi",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "StatefulSet", "another-agentic-rustfs");
            all_in(
                sec,
                &[
                    "volumeClaimTemplates:$",
                    r#"storageClassName: "longhorn"$"#,
                    r#"storage: "10Gi"$"#,
                ],
            )
        },
    );
    plan.check("RustFS on: the bucket is made by a hook Job after each sync, with RustFS's image and its credentials, signed", spec(&["-f", &rf_values]), |out| { let sec = &doc(out, "Job", "another-agentic-rustfs-bucket"); Ok(has(sec, "helm.sh/hook: post-install,post-upgrade$")? && grep(&["-Fq"], &format!("image: \"{RUSTFS_IMAGE}\""), sec)?.0 && has(sec, r#"value: "artifacts"$"#)? && has(sec, "--aws-sigv4")? && has(sec, "key: RUSTFS_SECRET_KEY$")? && has(sec, "readOnlyRootFilesystem: true$")?) });
    plan.check("RustFS on: the Job gives curl the credentials on its standard input, never on a command line", spec(&["-f", &rf_values]), |out| { let sec = &doc(out, "Job", "another-agentic-rustfs-bucket"); Ok(grep(&["-Fq"], "curl -fsS -o /dev/null -K - --aws-sigv4", sec)?.0 && lacks(sec, r#"--user|-u ""#)?) });
    plan.check(
        "RustFS on: RustFS and the orchestrator read the secret key from the same property",
        spec(&["-f", &rf_values]),
        |out| {
            same_property(
                out,
                ("another-agentic-rustfs", "RUSTFS_SECRET_KEY"),
                (
                    "another-agentic-orchestrator",
                    "artifacts-s3-secret-access-key",
                ),
            )
        },
    );
    plan.check(
        "RustFS on: in from the orchestrator and the bucket Job only, on 9000",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-rustfs");
            Ok(has(sec, "component: orchestrator$")?
                && has(sec, "component: rustfs-bucket$")?
                && has(sec, "port: 9000$")?
                && lacks(sec, "component: (edge|web|oauth2-proxy|chat|browser)$")?)
        },
    );
    plan.check(
        "RustFS on: out to DNS only (no ipBlock, no 443)",
        spec(&["-f", &rf_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-rustfs");
            Ok(has(sec, "^    - Egress$")?
                && has(sec, "port: 53$")?
                && lacks(sec, "ipBlock|port: 443")?)
        },
    );
    plan.check(
        "RustFS on: no volume for the directory store",
        spec(&["-f", &rf_values]),
        |out| lacks(out, "another-agentic-artifacts"),
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "--set",
        "orchestrator.artifacts.s3.bucket=other-bucket",
    ]));
    plan.check(
        "RustFS on with a bucket of its own: the orchestrator writes there",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.bucket=other-bucket",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^    bucket: "other-bucket"$"#)
        },
    );
    plan.check(
        "RustFS on with a bucket of its own: the Job makes that bucket, not rustfs.bucket",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.bucket=other-bucket",
        ]),
        |out| {
            let sec = &doc(out, "Job", "another-agentic-rustfs-bucket");
            Ok(has(
                &grep(&["-A1", "-E"], "name: BUCKET$", sec)?.1,
                r#"value: "other-bucket"$"#,
            )? && lacks(sec, r#"value: "artifacts"$"#)?)
        },
    );
    plan.require(spec(&["-f", &rf_values]));
    plan.require(spec(&[
        "-f", &rf_values, "-f", &br_values, "-f", &ws_values,
    ]));
    plan.runs("RustFS on: another workload's Secret (the browser's, the search pod's) leaves its checksum of secrets as it was (no restart)", vec![spec(&["-f", &rf_values]), spec(&["-f", &rf_values, "-f", &br_values, "-f", &ws_values])], |r| { let sum = |out: &str| secrets_checksum(out, "StatefulSet", "another-agentic-rustfs"); let before = sum(&r[0].out); Ok(!before.is_empty() && before == sum(&r[1].out)) });
    plan.require(spec(&["--set", "orchestrator.artifacts.store=fs"]));
    plan.runs(
        "artifacts: fs, said out loud, is the default render, byte for byte",
        vec![
            spec(&["--set", "orchestrator.artifacts.store=fs"]),
            spec(&[]),
        ],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: an artifact store that is neither fs nor s3",
        spec(&["--set", "orchestrator.artifacts.store=gcs"]),
    );
    plan.refuses(
        "refused: rustfs.enabled with the directory store (nothing would use it)",
        spec(&["--set", "rustfs.enabled=true"]),
    );
    plan.refuses(
        "refused: rustfs.enabled as a string",
        spec(&["--set-string", "rustfs.enabled=false"]),
    );
    plan.refuses(
        "refused: s3 with no bucket and no RustFS",
        spec(&["--set", "orchestrator.artifacts.store=s3"]),
    );
    plan.refuses(
        "refused: s3 with a bucket name S3 refuses",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=My_Bucket",
        ]),
    );
    plan.refuses("refused: a bucket with a dot on AWS (no endpoint: virtual-hosted style, where a dot breaks TLS)", spec(&["--set", "orchestrator.artifacts.store=s3", "--set", "orchestrator.artifacts.s3.bucket=agentic.files"]));
    plan.accepts(
        "a bucket with a dot behind an endpoint renders (path style)",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=agentic.files",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        ]),
    );
    plan.refuses(
        "refused: RustFS with an endpoint of its own",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        ]),
    );
    plan.refuses(
        "refused: an endpoint with credentials in it",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=b-1",
            "--set",
            "orchestrator.artifacts.s3.endpoint=https://a:b@s3.example.org",
        ]),
    );
    plan.refuses(
        "refused: a prefix that climbs",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=b-1",
            "--set",
            "orchestrator.artifacts.s3.prefix=a/../b",
        ]),
    );
    plan.refuses(
        "refused: a timeout of zero",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=b-1",
            "--set",
            "orchestrator.artifacts.s3.timeoutSecs=0",
        ]),
    );
    plan.refuses(
        "refused: s3 with no AWS property for the access key",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "externalSecrets.properties.artifactsS3AccessKeyId=",
        ]),
    );
    plan.refuses(
        "refused: RustFS without a digest",
        spec(&["-f", &rf_values, "--set", "rustfs.image.digest="]),
    );
    plan.require(spec(&[]));
}

const RUSTFS_IMAGE: &str = "docker.io/rustfs/rustfs:1.0.1-preview.17@sha256:662587e2bdb0262fbb570cd2e7d34467e601ff32b8256e3203dbde40557e0cd2";
