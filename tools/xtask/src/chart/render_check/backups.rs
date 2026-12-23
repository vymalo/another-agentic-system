//! Backups of the database cluster (issue #151; README.md, "Backups"): `backup.enabled`, off by default.
//!
//! Off, nothing of it is rendered (the Cluster's documents are tests/golden/db-default.yaml, byte for
//! byte, in the database section). On, the barman-cloud plugin archives the WAL and takes a base backup
//! to S3: an `ObjectStore` and a `ScheduledBackup` of the cluster's name, the plugin in the Cluster's
//! `spec.plugins`, and the credentials in an `ExternalSecret` that reads two properties of the AWS
//! secret, which are not the artifacts'.

use anyhow::{Context, Result};

use super::text::{
    all_in, awk_out, count, doc, has, images_ok, lacks, line_after, literal_secret_env, matching,
    top_level_block,
};
use super::{Chart, Plan};
use super::{awk_with, bare, grep, spec, tool};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bk_values = file("tests/backup.values.yaml");
    let bk_aws = file("tests/backup-aws.values.yaml");
    plan.require(spec(&[]));
    {
        let values = file("values.yaml");
        plan.plain(
            "backup: off by default in values.yaml (enabled false, no bucket, no region)",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                let block = top_level_block(&values, "backup")?;
                Ok(has(&block, "^  enabled: false$")?
                    && has(&block, r#"^    bucket: ""$"#)?
                    && has(&block, r#"^    region: ""$"#)?)
            },
        );
    }
    plan.check("backup: the default render has no ObjectStore, no ScheduledBackup, no plugin on the Cluster and no backup Secret", spec(&[]), |out| { lacks(out, "^kind: (ObjectStore|ScheduledBackup)$|barman|^  plugins:$|db-backup") });
    plan.check("backup: the default render's Cluster has no plugins and no archiver (the golden holds the rest)", spec(&[]), bk_no_plugin);
    // On, with every knob away from its default (an S3-compatible server).
    plan.require(spec(&["-f", &bk_values]));
    plan.check("backup: the Cluster loads the barman-cloud plugin as the WAL archiver, naming the ObjectStore of its own name", spec(&["-f", &bk_values]), |out| bk_plugin(&doc(out, "Cluster", "another-agentic-db")));
    plan.check("backup: the fixture's backup.serverName is the plugin entry's serverName parameter, below barmanObjectName, and the Cluster has no other", spec(&["-f", &bk_values]), |out| bk_server_name_set(&doc(out, "Cluster", "another-agentic-db")));
    // The two restore examples are the README's: what they name is what the chart renders (a rename in the chart breaks a restore nobody has rehearsed).
    {
        let example = file("examples/restore-cutover.yaml");
        plan.check("backup: examples/restore-cutover.yaml has the chart's cluster name, storage and plugin entry (the fixture's backup.serverName), and reads the old server name from the ObjectStore", spec(&["-f", &bk_values]), move |out| bk_cutover_example(&doc(out, "Cluster", "another-agentic-db"), &example));
    }
    {
        let example = file("examples/restore-cluster.yaml");
        plan.check("backup: examples/restore-cluster.yaml has no plugins entry (it must not archive), the chart's storage, and reads the cluster's own server name from the ObjectStore", spec(&["-f", &bk_values]), move |out| bk_test_example(&doc(out, "Cluster", "another-agentic-db"), &example));
    }
    plan.check(
        "backup: still one Cluster (three databases, one cluster, one object store)",
        spec(&["-f", &bk_values]),
        |out| count(out, "^kind: Cluster$", 1),
    );
    plan.check("backup: one ObjectStore (barmancloud.cnpg.io/v1) and one ScheduledBackup, both named like the cluster", spec(&["-f", &bk_values]), bk_one_each);
    plan.check("backup: the ScheduledBackup uses the plugin method, the plugin's name, a backup owned by it, on the cluster, and the fixture's immediate false", spec(&["-f", &bk_values]), |out| { let sec = &doc(out, "ScheduledBackup", "another-agentic-db"); all_in(sec, &["^  method: plugin$", r#"^    name: barman-cloud\.cloudnative-pg\.io$"#, "^  backupOwnerReference: self$", "^    name: another-agentic-db$", "^  immediate: false$"]) });
    plan.check("backup: the plugin's name is under pluginConfiguration and the cluster's under cluster (not swapped)", spec(&["-f", &bk_values]), |out| bk_sb_pairs(&doc(out, "ScheduledBackup", "another-agentic-db")));
    plan.check(
        "backup: the schedule has six fields, seconds first (the fixture's is 0 30 2 * * *)",
        spec(&["-f", &bk_values]),
        |out| bk_schedule_fields(&doc(out, "ScheduledBackup", "another-agentic-db")),
    );
    plan.check(
        "backup: the schedule is the fixture's",
        spec(&["-f", &bk_values]),
        |out| {
            let sec = &doc(out, "ScheduledBackup", "another-agentic-db");
            all_in(sec, &[r#"^  schedule: "0 30 2 \* \* \*"$"#])
        },
    );
    plan.check(
        "backup: the ObjectStore keeps a recovery window of the fixture's 4w",
        spec(&["-f", &bk_values]),
        |out| {
            let sec = &doc(out, "ObjectStore", "another-agentic-db");
            all_in(sec, &[r#"^  retentionPolicy: "4w"$"#])
        },
    );
    plan.check(
        "backup: the destination is s3://<bucket>/<prefix>, and the endpoint is the server's",
        spec(&["-f", &bk_values]),
        |out| {
            let sec = &doc(out, "ObjectStore", "another-agentic-db");
            all_in(
                sec,
                &[
                    r#"^    destinationPath: "s3://agentic-db-backups/netcup/prod"$"#,
                    r#"^    endpointURL: "http://object-store\.storage\.svc:9000"$"#,
                ],
            )
        },
    );
    plan.check("backup: accessKeyId is the key ACCESS_KEY_ID and secretAccessKey the key ACCESS_SECRET_KEY, each of the Secret another-agentic-db-backup (not swapped)", spec(&["-f", &bk_values]), |out| bk_cred_pairs(&doc(out, "ObjectStore", "another-agentic-db")));
    plan.check("backup: the credentials are two references, no value (both name the Secret, one the key id and one the secret key)", spec(&["-f", &bk_values]), |out| { let sec = &doc(out, "ObjectStore", "another-agentic-db"); Ok(count(sec, "^        name: another-agentic-db-backup$", 2)? && count(sec, "^        key: ", 2)? && !grep(&["-Eiq"], "(accessKeyId|secretAccessKey|sessionToken): [^ ]", sec)?.0) });
    plan.check("backup: the WAL's compression is the fixture's lz4 and the base backup's its snappy (not swapped)", spec(&["-f", &bk_values]), |out| bk_compression_pairs(&doc(out, "ObjectStore", "another-agentic-db")));
    plan.check("backup: the sidecar gets the region as AWS_DEFAULT_REGION and the fixture's two checksum settings, each with its own value", spec(&["-f", &bk_values]), |out| bk_env_pairs(&doc(out, "ObjectStore", "another-agentic-db")));
    plan.check("backup: the sidecar's resources are the fixture's: requests 50m and 128Mi, a limit of 512Mi (not swapped)", spec(&["-f", &bk_values]), |out| bk_resources_pairs(&doc(out, "ObjectStore", "another-agentic-db")));
    plan.check("backup: the ObjectStore has no serverName of its own (the plugin forbids one there; it is the Cluster's parameter)", spec(&["-f", &bk_values]), |out| { let sec = &doc(out, "ObjectStore", "another-agentic-db"); lacks(sec, "^ +serverName:") });
    plan.check("backup: the credentials' ExternalSecret reads the two backup properties of the AWS secret, on the ClusterSecretStore ssegning-aws, and only those", spec(&["-f", &bk_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-db-backup"); all_in(sec, &["^    name: ssegning-aws$", "^    kind: ClusterSecretStore$", "^        key: prod/another-agentic/env$", "^        property: backup_s3_access_key_id$", "^        property: backup_s3_secret_access_key$", "^    - secretKey: ACCESS_KEY_ID$", "^    - secretKey: ACCESS_SECRET_KEY$"]) });
    plan.check("backup: the secretKey ACCESS_KEY_ID reads backup_s3_access_key_id and ACCESS_SECRET_KEY reads backup_s3_secret_access_key (not swapped)", spec(&["-f", &bk_values]), |out| bk_es_pairs(&doc(out, "ExternalSecret", "another-agentic-db-backup")));
    plan.check(
        "backup: exactly two properties are read",
        spec(&["-f", &bk_values]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-db-backup");
            count(sec, "^        property: ", 2)
        },
    );
    plan.check("backup: the Secret it makes is the one the ObjectStore names, and carries the cnpg.io/reload label (harmless: the sidecar re-reads the Secret at each call)", spec(&["-f", &bk_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-db-backup"); all_in(sec, &["^    name: another-agentic-db-backup$", r#"^          cnpg\.io/reload: "true"$"#]) });
    plan.check(
        "backup: the artifacts' properties are not read by it",
        spec(&["-f", &bk_values]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-db-backup");
            lacks(sec, "artifacts_s3")
        },
    );
    plan.check(
        "backup: still no Secret object (the credentials are an ExternalSecret)",
        spec(&["-f", &bk_values]),
        |out| lacks(out, "^kind: Secret$"),
    );
    plan.check("backup: no token-looking value in the render", spec(&["-f", &bk_values]), |out| { lacks(out, "(ghp_|github_pat_|gho_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16}|xox[bp]-|eyJ[A-Za-z0-9_-]{20})") });
    plan.check(
        "backup: no secret-named environment variable has a literal value",
        spec(&["-f", &bk_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "backup: every image is still pinned",
        spec(&["-f", &bk_values]),
        images_ok,
    );
    plan.check(
        "backup: five ExternalSecrets, one more than the default's four (the backup credentials')",
        spec(&["-f", &bk_values]),
        |out| count(out, "^kind: ExternalSecret$", 5),
    );
    // Whatever else is rendered is what the default render holds, so turning backups on restarts no pod (the pods' checksums are of externalsecrets.yaml
    // and of the ConfigMaps, and the backup Secret is in a file of its own) and changes the Cluster by its `plugins` lines only.
    // the blank line Helm 4 puts before each `---` is the renderer's, not the document's: it is dropped before the compare (ADR 0105)
    plan.runs("backup: on, every other document is the default render's, byte for byte (no pod restarts), and the Cluster differs by its plugins block only", vec![spec(&[]), spec(&["-f", &bk_values])], |r| bk_additive(&r[0].out, &r[1].out));
    // On, with every default left alone, to AWS S3 (an empty endpoint).
    plan.require(spec(&["-f", &bk_aws]));
    plan.check("backup, AWS: the destination is the bucket's root, there is no endpoint, retention is 28d and both compressions are gzip", spec(&["-f", &bk_aws]), |out| { let sec = &doc(out, "ObjectStore", "another-agentic-db"); Ok(has(sec, r#"^    destinationPath: "s3://agentic-db-backups/"$"#)? && !grep(&["-q"], "endpointURL", sec)?.0 && has(sec, r#"^  retentionPolicy: "28d"$"#)? && count(sec, "^      compression: gzip$", 2)?) });
    plan.check(
        "backup, AWS: the region is the sidecar's AWS_DEFAULT_REGION",
        spec(&["-f", &bk_aws]),
        |out| {
            let sec = &doc(out, "ObjectStore", "another-agentic-db");
            line_after(
                sec,
                "^      - name: AWS_DEFAULT_REGION$",
                1,
                r#"^        value: "eu-central-1"$"#,
            )
        },
    );
    plan.check(
        "backup, AWS: no resources key and no other variable",
        spec(&["-f", &bk_aws]),
        |out| {
            let sec = &doc(out, "ObjectStore", "another-agentic-db");
            Ok(lacks(sec, "^    resources:")? && count(sec, "^      - name: ", 1)?)
        },
    );
    plan.check(
        "backup, AWS: a daily 03:17:00 schedule and a first backup at once",
        spec(&["-f", &bk_aws]),
        |out| {
            let sec = &doc(out, "ScheduledBackup", "another-agentic-db");
            all_in(
                sec,
                &[r#"^  schedule: "0 17 3 \* \* \*"$"#, "^  immediate: true$"],
            )
        },
    );
    plan.check("backup, AWS: backup.serverName unset renders no serverName on the plugin entry (the cluster's own name is the server)", spec(&["-f", &bk_aws]), |out| { let sec = &doc(out, "Cluster", "another-agentic-db"); Ok(has(sec, "^        barmanObjectName: another-agentic-db$")? && !grep(&["-q"], "serverName", sec)?.0) });
    plan.require(spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=/a//b/"]));
    plan.check(
        "backup: a prefix is joined by its non-empty parts (/a//b/ is a/b)",
        spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=/a//b/"]),
        |out| {
            has(
                &doc(out, "ObjectStore", "another-agentic-db"),
                r#"^    destinationPath: "s3://agentic-db-backups/a/b"$"#,
            )
        },
    );
    plan.require(spec(&[
        "-f",
        &bk_aws,
        "--set",
        "externalSecrets.enabled=false",
    ]));
    plan.check("backup, ExternalSecrets off: the ObjectStore still names the Secret, which is the deployment's own, and no ExternalSecret is rendered", spec(&["-f", &bk_aws, "--set", "externalSecrets.enabled=false"]), |out| { Ok(lacks(out, "^kind: ExternalSecret$")? && has(out, "^        name: another-agentic-db-backup$")? && has(out, "^kind: ObjectStore$")?) });
    plan.accepts(
        "backup, ExternalSecrets off: the properties' names are not asked for",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "externalSecrets.enabled=false",
            "--set",
            "externalSecrets.properties.backupS3AccessKeyId=",
            "--set",
            "externalSecrets.properties.backupS3SecretAccessKey=",
        ]),
    );
    plan.runs(
        "backup: the properties' names are values",
        vec![bare(
            "x",
            "a",
            &[
                "-f",
                &bk_aws,
                "--set",
                "externalSecrets.properties.backupS3AccessKeyId=other_id",
                "--set",
                "externalSecrets.properties.backupS3SecretAccessKey=other_key",
            ],
        )],
        |r| Ok(matching(&r[0].out, r"property: other_(id|key)$")? == 2),
    );
    {
        let specs = ["28d", "27d", "1d", "1w", "4w"]
            .iter()
            .map(|v| {
                bare(
                    "x",
                    "a",
                    &["-f", &bk_aws, "--set", &format!("backup.retention={v}")],
                )
            })
            .collect();
        plan.runs(
            "backup: a retention of 28d, 27d, 1d, 1w and 4w is accepted (28 days is the ceiling)",
            specs,
            |r| Ok(r.iter().all(|r| r.ok)),
        );
    }
    {
        let specs = [&"a".repeat(63), "another-agentic-db-2", "0", "9-9"]
            .iter()
            .map(|v| {
                bare(
                    "x",
                    "a",
                    &[
                        "-f",
                        &bk_aws,
                        "--set-string",
                        &format!("backup.serverName={v}"),
                    ],
                )
            })
            .collect();
        plan.runs("backup: a server name of 63 characters, one with digits and dashes, and a digits-only one given as a string are accepted", specs, |r| Ok(r.iter().all(|r| r.ok)));
    }
    {
        let specs = ["a/.b", "a.b/c"]
            .iter()
            .map(|v| {
                bare(
                    "x",
                    "a",
                    &["-f", &bk_aws, "--set", &format!("backup.s3.prefix={v}")],
                )
            })
            .collect();
        plan.runs("backup: a prefix with a dotted segment that is not only dots (a/.b, a.b/c) is accepted", specs, |r| Ok(r.iter().all(|r| r.ok)));
    }
    plan.accepts(
        "backup: a cron with a step, a list and a name (0 */15 1-5 * * MON,FRI) is accepted",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            r#"backup.schedule.cron=0 */15 1-5 * * MON\,FRI"#,
        ]),
    );
    plan.accepts(
        "backup: a hostname-style bucket with dots is accepted with an endpoint",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.s3.bucket=my.bucket.example",
            "--set",
            "backup.s3.endpoint=https://s3.example.org",
        ]),
    );
    plan.accepts(
        "backup, off: its settings are not checked (nothing of it is written)",
        spec(&[
            "--set",
            "backup.retention=99m",
            "--set",
            "backup.schedule.cron=x",
            "--set",
            "backup.s3.bucket=A",
        ]),
    );
    plan.accepts(
        "backup, off: a coder Secret may have any name",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
            "--set",
            "sharedDatabase.coders[0].secretName=another-agentic-db-backup",
        ]),
    );
    plan.refuses(
        "refused: backups on without a bucket",
        spec(&["-f", &bk_aws, "--set", "backup.s3.bucket="]),
    );
    plan.refuses(
        "refused: a bucket that is not a bucket name",
        spec(&["-f", &bk_aws, "--set", "backup.s3.bucket=Agentic_DB"]),
    );
    plan.refuses(
        "refused: a dotted bucket with no endpoint (AWS)",
        spec(&["-f", &bk_aws, "--set", "backup.s3.bucket=my.bucket.example"]),
    );
    plan.refuses(
        "refused: backups on without a region",
        spec(&["-f", &bk_aws, "--set", "backup.s3.region="]),
    );
    plan.refuses(
        "refused: a region that is not a region name",
        spec(&["-f", &bk_aws, "--set", "backup.s3.region=EU_Central"]),
    );
    plan.refuses(
        "refused: a backup endpoint that is not http(s)",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.s3.endpoint=ftp://object-store:9000",
        ]),
    );
    plan.refuses(
        "refused: a backup endpoint with credentials in it",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.s3.endpoint=http://user:pass@object-store:9000",
        ]),
    );
    plan.refuses(
        "refused: a prefix with ..",
        spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=a/../b"]),
    );
    plan.refuses(
        "refused: a prefix with a space",
        spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=a b"]),
    );
    plan.refuses(
        "refused: a prefix with a . segment in the middle",
        spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=a/./b"]),
    );
    plan.refuses(
        "refused: a prefix that starts with a . segment",
        spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=./a"]),
    );
    plan.refuses(
        "refused: a prefix that is only a dot",
        spec(&["-f", &bk_aws, "--set", "backup.s3.prefix=."]),
    );
    plan.refuses(
        "refused: a backup endpoint with a space",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.s3.endpoint=http://object-store:9000/a b",
        ]),
    );
    plan.refuses(
        "refused: a backup endpoint with a double quote",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            r#"backup.s3.endpoint=http://object-store:9000/a"b"#,
        ]),
    );
    plan.refuses(
        "refused: a backup endpoint with a single quote",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.s3.endpoint=http://object-store:9000/a'b",
        ]),
    );
    plan.refuses(
        "refused: a server name in upper case",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=Another-DB"]),
    );
    plan.refuses(
        "refused: a server name that starts with a dash",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=-db"]),
    );
    plan.refuses(
        "refused: a server name that ends with a dash",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=db-"]),
    );
    plan.refuses(
        "refused: a server name with an underscore",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=db_2"]),
    );
    plan.refuses(
        "refused: a server name with a dot",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=db.2"]),
    );
    plan.refuses(
        "refused: a server name with a slash (a path into the bucket)",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=a/b"]),
    );
    plan.refuses(
        "refused: a server name of 64 characters",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.serverName=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ]),
    );
    plan.refuses(
        "refused: a server name that is a number (not a string)",
        spec(&["-f", &bk_aws, "--set", "backup.serverName=123"]),
    );
    plan.refuses(
        "refused: a server name that is a list",
        spec(&["-f", &bk_aws, "--set-json", r#"backup.serverName=["a"]"#]),
    );
    plan.refuses(
        "refused: backups on without the access key's AWS property",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "externalSecrets.properties.backupS3AccessKeyId=",
        ]),
    );
    plan.refuses(
        "refused: backups on without the secret key's AWS property",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "externalSecrets.properties.backupS3SecretAccessKey=",
        ]),
    );
    plan.refuses(
        "refused: the two backup credentials on one AWS property",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "externalSecrets.properties.backupS3SecretAccessKey=backup_s3_access_key_id",
        ]),
    );
    plan.refuses("refused: the backup credentials on the artifacts' access key property (the orchestrator's pod reads that one)", spec(&["-f", &bk_aws, "--set", "externalSecrets.properties.backupS3AccessKeyId=artifacts_s3_access_key_id"]));
    plan.refuses(
        "refused: the backup credentials on the artifacts' secret key property",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "externalSecrets.properties.backupS3SecretAccessKey=artifacts_s3_secret_access_key",
        ]),
    );
    plan.refuses("refused: a retention of 29 days (a window of W days keeps data W+1 days: 29 would break the 30-day sentence)", spec(&["-f", &bk_aws, "--set", "backup.retention=29d"]));
    plan.refuses(
        "refused: a retention of 30 days",
        spec(&["-f", &bk_aws, "--set", "backup.retention=30d"]),
    );
    plan.refuses(
        "refused: a retention of 31 days",
        spec(&["-f", &bk_aws, "--set", "backup.retention=31d"]),
    );
    plan.refuses(
        "refused: a retention of 5 weeks (35 days)",
        spec(&["-f", &bk_aws, "--set", "backup.retention=5w"]),
    );
    plan.refuses(
        "refused: a retention in months",
        spec(&["-f", &bk_aws, "--set", "backup.retention=2m"]),
    );
    plan.refuses(
        "refused: a retention of one month",
        spec(&["-f", &bk_aws, "--set", "backup.retention=1m"]),
    );
    plan.refuses(
        "refused: a retention of 0 days",
        spec(&["-f", &bk_aws, "--set", "backup.retention=0d"]),
    );
    plan.refuses(
        "refused: a retention of 365 days",
        spec(&["-f", &bk_aws, "--set", "backup.retention=365d"]),
    );
    plan.refuses(
        "refused: a retention too long to be a number of days",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.retention=99999999999999999999d",
        ]),
    );
    plan.refuses(
        "refused: a retention with no unit",
        spec(&["-f", &bk_aws, "--set-string", "backup.retention=28"]),
    );
    plan.refuses(
        "refused: a retention with a unit that is not d or w",
        spec(&["-f", &bk_aws, "--set", "backup.retention=28h"]),
    );
    plan.refuses(
        "refused: an empty retention",
        spec(&["-f", &bk_aws, "--set", "backup.retention="]),
    );
    plan.refuses(
        "refused: a Unix cron of five fields",
        spec(&["-f", &bk_aws, "--set", "backup.schedule.cron=17 3 * * *"]),
    );
    plan.refuses(
        "refused: a cron of seven fields",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.schedule.cron=0 0 17 3 * * *",
        ]),
    );
    plan.refuses(
        "refused: an empty cron",
        spec(&["-f", &bk_aws, "--set", "backup.schedule.cron="]),
    );
    plan.refuses(
        "refused: a cron descriptor (one field)",
        spec(&["-f", &bk_aws, "--set", "backup.schedule.cron=@daily"]),
    );
    plan.refuses(
        "refused: a cron field with a character that is not cron's",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "backup.schedule.cron=0 17 3 * * *;x",
        ]),
    );
    plan.refuses(
        "refused: backup.enabled as a string",
        spec(&["-f", &bk_aws, "--set-string", "backup.enabled=true"]),
    );
    plan.refuses(
        "refused: backup.enabled as a number",
        spec(&["-f", &bk_aws, "--set", "backup.enabled=1"]),
    );
    plan.refuses("refused: backup.enabled as the string false (a flag that is not a boolean is refused whatever it says)", spec(&["-f", &bk_aws, "--set-string", "backup.enabled=false"]));
    plan.refuses(
        "refused: backup.schedule.immediate as a string",
        spec(&[
            "-f",
            &bk_aws,
            "--set-string",
            "backup.schedule.immediate=true",
        ]),
    );
    plan.refuses(
        "refused: a compression the WAL does not take",
        spec(&["-f", &bk_aws, "--set", "backup.wal.compression=lz5"]),
    );
    plan.refuses(
        "refused: a compression the base backup does not take (zstd is the WAL's)",
        spec(&["-f", &bk_aws, "--set", "backup.data.compression=zstd"]),
    );
    plan.refuses(
        "refused: an empty compression",
        spec(&["-f", &bk_aws, "--set", "backup.wal.compression="]),
    );
    plan.refuses(
        "refused: a sidecar variable whose name says secret",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"BACKUP_SECRET","value":"x"}]"#,
        ]),
    );
    plan.refuses(
        "refused: a sidecar variable whose name says key",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"AWS_ACCESS_KEY_ID","value":"x"}]"#,
        ]),
    );
    plan.refuses(
        "refused: a sidecar variable whose name says token",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"AWS_SESSION_TOKEN","value":"x"}]"#,
        ]),
    );
    plan.refuses(
        "refused: a sidecar variable whose name says password",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"DB_PASSWORD","value":"x"}]"#,
        ]),
    );
    plan.refuses(
        "refused: a sidecar variable set twice",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"FOO","value":"1"},{"name":"FOO","value":"2"}]"#,
        ]),
    );
    plan.refuses(
        "refused: a sidecar variable that is the region (backup.s3.region sets it)",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"AWS_DEFAULT_REGION","value":"eu-west-1"}]"#,
        ]),
    );
    plan.refuses("refused: a sidecar variable from a Secret (valueFrom)", spec(&["-f", &bk_aws, "--set-json", r#"backup.sidecar.env=[{"name":"FOO","valueFrom":{"secretKeyRef":{"name":"s","key":"k"}}}]"#]));
    plan.refuses(
        "refused: a sidecar variable whose value is not a string",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"FOO","value":1}]"#,
        ]),
    );
    plan.refuses(
        "refused: a sidecar variable with a lower-case name",
        spec(&[
            "-f",
            &bk_aws,
            "--set-json",
            r#"backup.sidecar.env=[{"name":"foo","value":"1"}]"#,
        ]),
    );
    plan.refuses(
        "refused: sidecar.env as a map",
        spec(&["-f", &bk_aws, "--set", "backup.sidecar.env.FOO=1"]),
    );
    plan.refuses(
        "refused: sidecar resources with a key that is not requests or limits",
        spec(&["-f", &bk_aws, "--set", "backup.sidecar.resources.claims=x"]),
    );
    plan.refuses(
        "refused: sidecar resources that are not a map",
        spec(&[
            "-f",
            &bk_aws,
            "--set-string",
            "backup.sidecar.resources=big",
        ]),
    );
    plan.refuses(
        "refused: a coder Secret named like the backups' credentials",
        spec(&[
            "-f",
            &bk_aws,
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
            "--set",
            "sharedDatabase.coders[0].secretName=another-agentic-db-backup",
        ]),
    );
    plan.runs(
        "the refusal of a long retention says the key and the limit",
        vec![bare(
            "x",
            "x",
            &["-f", &bk_aws, "--set", "backup.retention=29d"],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                r#"backup.retention "29d" is more than 28 days"#,
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
    plan.runs(
        "the refusal of a bad server name says the key and the rule",
        vec![bare(
            "x",
            "x",
            &["-f", &bk_aws, "--set", "backup.serverName=Bad_Name"],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                "backup.serverName must be a name of at most 63 lower-case letters",
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
    plan.runs(
        "the refusal of months says to write the days",
        vec![bare(
            "x",
            "x",
            &["-f", &bk_aws, "--set", "backup.retention=2m"],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                "the unit m (months) is refused",
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
    plan.runs(
        "the refusal of a five-field cron says seconds come first",
        vec![bare(
            "x",
            "x",
            &["-f", &bk_aws, "--set", "backup.schedule.cron=17 3 * * *"],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                "backup.schedule.cron must have six fields, seconds first",
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
    plan.runs("the refusal of a missing property says which and what to do", vec![bare("x", "x", &["-f", &bk_aws, "--set", "externalSecrets.properties.backupS3AccessKeyId="])], |r| Ok(grep(&["-q"], "backup.enabled needs externalSecrets.properties.backupS3AccessKeyId and backupS3SecretAccessKey", &format!("{}{}", r[0].out, r[0].err))?.0));
    plan.require(spec(&[]));
}

fn bk_no_plugin(render: &str) -> Result<bool> {
    let cluster = doc(render, "Cluster", "another-agentic-db");
    Ok(!has(&cluster, "^  plugins:|isWALArchiver")?)
}

fn bk_plugin(cluster: &str) -> Result<bool> {
    let plugin = r"^    - name: barman-cloud\.cloudnative-pg\.io$";
    Ok(all_in(cluster, &["^  plugins:$"])?
        && line_after(cluster, "^  plugins:$", 1, plugin)?
        && line_after(cluster, plugin, 1, "^      isWALArchiver: true$")?
        && line_after(
            cluster,
            "^      isWALArchiver: true$",
            1,
            "^      parameters:$",
        )?
        && line_after(
            cluster,
            "^      parameters:$",
            1,
            "^        barmanObjectName: another-agentic-db$",
        )?)
}

fn bk_server_name_set(cluster: &str) -> Result<bool> {
    Ok(line_after(
        cluster,
        "^        barmanObjectName: another-agentic-db$",
        1,
        r#"^        serverName: "another-agentic-db-2"$"#,
    )? && count(cluster, "^ +serverName:", 1)?)
}

/// The lines of a top-level key of `spec` under `spec:`, quotes dropped (the render quotes, the
/// examples do not).
fn bk_block(key: &str, text: &str) -> Result<String> {
    let program = r#"$0 == k { on = 1; print; next } on && /^    / { print; next } { on = 0 }"#;
    let block = awk_with(&[("k", &format!("  {key}:"))], program, text)?.1;
    Ok(block.replace('"', ""))
}

/// The two restore examples are the README's: what they name is what the chart renders (a rename in
/// the chart breaks a restore nobody has rehearsed).
fn bk_cutover_example(cluster: &str, example: &str) -> Result<bool> {
    let ex = std::fs::read_to_string(example).unwrap_or_default();
    Ok(bk_block("plugins", cluster)? == bk_block("plugins", &ex)?
        && bk_block("storage", cluster)? == bk_block("storage", &ex)?
        && line_after(&ex, "^metadata:$", 1, "^  name: another-agentic-db$")?
        && line_after(
            &ex,
            "^          barmanObjectName: another-agentic-db$",
            1,
            "^          serverName: another-agentic-db$",
        )?
        && line_after(&ex, "^    recovery:$", 1, "^      source: source$")?)
}

fn bk_test_example(cluster: &str, example: &str) -> Result<bool> {
    let ex = std::fs::read_to_string(example).unwrap_or_default();
    Ok(!has(&ex, "^  plugins:")?
        && bk_block("storage", cluster)? == bk_block("storage", &ex)?
        && line_after(
            &ex,
            "^metadata:$",
            1,
            "^  name: another-agentic-db-restore$",
        )?
        && line_after(
            &ex,
            "^          barmanObjectName: another-agentic-db$",
            1,
            "^          serverName: another-agentic-db$",
        )?)
}

fn bk_one_each(render: &str) -> Result<bool> {
    let named = "^  name: another-agentic-db$";
    Ok(count(render, "^kind: ObjectStore$", 1)?
        && count(render, "^kind: ScheduledBackup$", 1)?
        && has(render, r"^apiVersion: barmancloud\.cnpg\.io/v1$")?
        && has(&doc(render, "ObjectStore", "another-agentic-db"), named)?
        && has(&doc(render, "ScheduledBackup", "another-agentic-db"), named)?)
}

fn bk_sb_pairs(backup: &str) -> Result<bool> {
    Ok(line_after(
        backup,
        "^  pluginConfiguration:$",
        1,
        r"^    name: barman-cloud\.cloudnative-pg\.io$",
    )? && line_after(backup, "^  cluster:$", 1, "^    name: another-agentic-db$")?)
}

fn bk_schedule_fields(backup: &str) -> Result<bool> {
    let program = r#"/^  schedule: / { n = split($2, a, " "); print n }"#;
    let fields = tool("awk", &["-F\"", program], &[], backup)?.1;
    Ok(grep(&["-qx"], "6", &fields)?.0)
}

/// The key id is read from `ACCESS_KEY_ID` and the secret key from `ACCESS_SECRET_KEY`, each from the
/// Secret of its own name (not swapped).
fn bk_cred_pairs(store: &str) -> Result<bool> {
    let secret = "^        name: another-agentic-db-backup$";
    Ok(line_after(store, "^      accessKeyId:$", 1, secret)?
        && line_after(
            store,
            "^      accessKeyId:$",
            2,
            "^        key: ACCESS_KEY_ID$",
        )?
        && line_after(store, "^      secretAccessKey:$", 1, secret)?
        && line_after(
            store,
            "^      secretAccessKey:$",
            2,
            "^        key: ACCESS_SECRET_KEY$",
        )?)
}

fn bk_compression_pairs(store: &str) -> Result<bool> {
    Ok(
        line_after(store, "^    wal:$", 1, "^      compression: lz4$")?
            && line_after(store, "^    data:$", 1, "^      compression: snappy$")?,
    )
}

/// Each variable has its own value: the region, then the fixture's two checksum settings, which
/// differ so that a swap shows.
fn bk_env_pairs(store: &str) -> Result<bool> {
    Ok(line_after(
        store,
        "^      - name: AWS_DEFAULT_REGION$",
        1,
        r#"^        value: "us-east-1"$"#,
    )? && line_after(
        store,
        "^      - name: AWS_REQUEST_CHECKSUM_CALCULATION$",
        1,
        r#"^        value: "when_required"$"#,
    )? && line_after(
        store,
        "^      - name: AWS_RESPONSE_CHECKSUM_VALIDATION$",
        1,
        r#"^        value: "when_supported"$"#,
    )?)
}

fn bk_resources_pairs(store: &str) -> Result<bool> {
    Ok(has(store, "^    resources:$")?
        && line_after(store, "^      requests:$", 1, "^        cpu: 50m$")?
        && line_after(store, "^      requests:$", 2, "^        memory: 128Mi$")?
        && line_after(store, "^      limits:$", 1, "^        memory: 512Mi$")?)
}

/// `ACCESS_KEY_ID` is filled from the key id's property and `ACCESS_SECRET_KEY` from the secret
/// key's (not swapped).
fn bk_es_pairs(external: &str) -> Result<bool> {
    Ok(line_after(
        external,
        "^    - secretKey: ACCESS_KEY_ID$",
        3,
        "^        property: backup_s3_access_key_id$",
    )? && line_after(
        external,
        "^    - secretKey: ACCESS_SECRET_KEY$",
        3,
        "^        property: backup_s3_secret_access_key$",
    )?)
}

/// The render without what backups add.
fn bk_strip(render: &str) -> Result<String> {
    let program = r#"
    function flush() {
      if (buf != "" && buf !~ /(^|\n)kind: (ObjectStore|ScheduledBackup)\n/ && !(buf ~ /(^|\n)kind: ExternalSecret\n/ && buf ~ /\n  name: another-agentic-db-backup\n/)) printf "---\n%s", buf
      buf = ""
    }
    /^---$/ { flush(); skip = 0; next }
    /^  plugins:$/ { skip = 1; next }
    skip && /^    / { next }
    { skip = 0; buf = buf $0 "\n" }
    END { flush() }"#;
    awk_out(program, render)
}

/// Whatever else is rendered is what the default render holds, so turning backups on restarts no pod
/// (the pods' checksums are of externalsecrets.yaml and of the ConfigMaps, and the backup Secret is
/// in a file of its own) and changes the Cluster by its `plugins` lines only.
///
/// The blank line Helm 4 puts before each `---` is the renderer's, not the document's: it is dropped
/// before the compare (ADR 0105).
fn bk_additive(default: &str, render: &str) -> Result<bool> {
    let shown = |out: &str| -> Result<String> { Ok(grep(&["-v"], "^$", &bk_strip(out)?)?.1) };
    Ok(shown(default)? == shown(render)?)
}
