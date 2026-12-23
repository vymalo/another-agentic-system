//! `cargo xtask cluster backup-e2e`: the chart's database backups (issue #151, deploy/chart/README.md
//! "Backups"). Does what the chart renders back the database up to S3, and does
//! examples/restore-cluster.yaml, applied as written, bring the data back? CloudNativePG, the
//! barman-cloud plugin, cert-manager and a RustFS are real. The chart's own templates cnpg-clusters.yaml
//! and cnpg-backup.yaml are applied, with the values of deploy/chart/tests/backup-e2e/values.yaml over
//! examples/netcup.values.yaml. `backup-e2e render` needs only helm: it prints the objects and checks
//! them. In order:
//! 1. the three charts of UPSTREAM (cert-manager, the operator, the plugin), compared with their pinned
//!    checksums and installed: the plugin in the operator's namespace (it must be there);
//! 2. a RustFS with credentials made for the run and the bucket the ObjectStore names; the same
//!    credentials in the Secret `another-agentic-db-backup`, which the chart's ExternalSecret would have
//!    made (ExternalSecrets are off);
//! 3. the chart's database objects: the Cluster (with the plugin entry), the ObjectStore and the
//!    ScheduledBackup (a cron of every minute, `immediate` as the chart has it); the Cluster is Ready;
//! 4. the migrations of orchestrator/crates/store-postgres, in order, as the owner `orchestrator`, and one
//!    thread with a known title; a WAL segment is switched, so that one is archived;
//! 5. `ContinuousArchiving` is True; a Backup the ScheduledBackup made AFTER that thread was written is
//!    `completed`, made by the plugin; `LastBackupSucceeded` is True and the ObjectStore's
//!    `serverRecoveryWindow` says it; the bucket holds the base backup and WAL;
//! 6. the schedule is suspended (the newest base backup is then the one restored), a second thread is
//!    written AFTER that backup and its WAL segment is switched and waited for in `pg_stat_archiver` and
//!    in the bucket: only the WAL has it;
//! 7. examples/restore-cluster.yaml applied as it is written (its storage class is `longhorn`, the chart's
//!    default: the kind cluster gets a class of that name, with the provisioner of `standard`), the new
//!    cluster is Ready, and `SELECT title FROM threads` as the owner returns BOTH titles, with the tables
//!    of the source;
//! 8. the restore archived nothing: the bucket still holds one server folder, after a WAL switch of the
//!    restored cluster and a wait;
//! 9. none of the run's credentials is in a log or in an object of the namespace.
//!
//! What it does NOT prove: the netcup cluster (its CloudNativePG version, its Argo CD, its storage class,
//! the pod rolling when the Cluster gains the plugin, the AWS S3 bucket and its IAM user), the
//! ExternalSecret that makes the credentials Secret, the retention (28 days: nothing here ages a backup),
//! the cutover of `examples/restore-cutover.yaml`, a restore to a point in time, or a database with the
//! chat agent's and the coders' roles.
//!
//! It runs only on a throwaway cluster that reaches docker.io, ghcr.io, quay.io and github.com: see
//! [`super::throwaway`]. Needs kubectl, helm (3.19), jq, curl, openssl, tar and sha256sum (or shasum).
//! Variables: `BACKUP_E2E_NAMESPACE` (backup-e2e; the operator and the plugin go in `<it>-operators`,
//! cert-manager in `<it>-cert-manager`), `BACKUP_E2E_ALLOW_ANY_CONTEXT`, `HELM_TIMEOUT` (8m),
//! `CLUSTER_TIMEOUT_SECS` (480), `BACKUP_TIMEOUT_SECS` (420), `WAL_TIMEOUT_SECS` (180),
//! `RESTORE_TIMEOUT_SECS` (600).

use std::fs;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};

use super::postgres::{
    CLUSTERS, DB, EVERY, OPERATORS, PINS, as_owner, established, install_operator, primary, query,
};
use super::throwaway::{
    Lab, Scenario, chart, count, has, jq, kinds, must, namespace, need, note, ok, pin, quoted,
    random_hex, render, seconds, step, until,
};
use crate::util::root;

pub const SCENARIO: Scenario = Scenario {
    name: PINS,
    var: "BACKUP_E2E",
    does: "installs Helm releases, applies CRDs and deletes namespaces",
    spaces: &["", OPERATORS, CERT_MANAGER],
    groups: &[
        "postgresql.cnpg.io",
        "barmancloud.cnpg.io",
        "cert-manager.io",
    ],
    whose: "CloudNativePG, the barman-cloud plugin or cert-manager",
    refused: "this scenario installs those itself and deletes their CRDs when it ends, so it needs a cluster that has none (kind delete cluster, kind create cluster)",
    helm_timeout: "8m",
    diagnostics,
    drain,
    run,
};

const CERT_MANAGER: &str = "-cert-manager";
const RESTORED: &str = "another-agentic-db-restore";
const CREDENTIALS: &str = "another-agentic-db-backup";
const BACKUPS: &str = "backups.postgresql.cnpg.io";
const SCHEDULES: &str = "scheduledbackups.postgresql.cnpg.io";
const STORES: &str = "objectstores.barmancloud.cnpg.io";
const SEGMENT: &str = "SELECT pg_walfile_name(pg_switch_wal() - 1)";
const TITLE_A: &str = "backup-e2e: before the base backup";
const TITLE_B: &str = "backup-e2e: after the base backup, in the WAL only";

/// The chart's two files that make the database objects. The endpoint names the namespace.
fn render_objects(ns: &str) -> Result<String> {
    let values = |file: &str| chart().join(file).display().to_string();
    render(
        ns,
        &[
            "-f",
            &values("examples/netcup.values.yaml"),
            "-f",
            &values("tests/backup-e2e/values.yaml"),
            "--set",
            &format!("backup.s3.endpoint=http://rustfs.{ns}.svc:9000"),
            "--show-only",
            "templates/cnpg-clusters.yaml",
            "--show-only",
            "templates/cnpg-backup.yaml",
        ]
        .map(String::from),
    )
}

/// What the scenario reads of a render.
#[derive(Debug, PartialEq)]
struct Facts {
    bucket: String,
    prefix: String,
    region: String,
    storage_class: String,
    storage_size: String,
}

impl std::fmt::Display for Facts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "bucket {}, prefix {}, region {}, storage {} {}",
            self.bucket, self.prefix, self.region, self.storage_size, self.storage_class
        )
    }
}

/// What the rest of the scenario depends on is in the render, and `restore`
/// (examples/restore-cluster.yaml) can be applied as it is written.
fn check_render(render: &str, restore: &str) -> Result<Facts> {
    let made = kinds(render);
    ensure!(
        made.len() == 3,
        "the render is not exactly three objects (Cluster, ObjectStore, ScheduledBackup): {}",
        made.join(" ")
    );
    for kind in ["Cluster", "ObjectStore", "ScheduledBackup"] {
        ensure!(made.contains(&kind), "the render has no {kind}");
    }
    ensure!(
        has(render, &format!("  name: {DB}")),
        "the render does not name the cluster {DB}"
    );
    ensure!(
        count(render, &format!("        name: {CREDENTIALS}")) == 2,
        "the ObjectStore does not name the Secret {CREDENTIALS} twice (its two keys)"
    );
    for key in ["ACCESS_KEY_ID", "ACCESS_SECRET_KEY"] {
        ensure!(
            has(render, &format!("        key: {key}")),
            "the ObjectStore does not read the key {key}"
        );
    }
    ensure!(
        has(render, &format!("        barmanObjectName: {DB}")),
        "the Cluster's plugin entry does not name the ObjectStore {DB}"
    );
    let destination = quoted(render, "destinationPath");
    let Some((bucket, prefix)) = destination
        .strip_prefix("s3://")
        .and_then(|path| path.split_once('/'))
    else {
        bail!(
            "the ObjectStore's destinationPath has no bucket and prefix (the test wants both): '{destination}'"
        );
    };
    let region = render
        .find("name: AWS_DEFAULT_REGION\n")
        .map_or("", |at| quoted(&render[at..], "value"));
    let facts = Facts {
        bucket: bucket.to_string(),
        prefix: prefix.to_string(),
        region: region.to_string(),
        storage_class: quoted(render, "storageClass").to_string(),
        storage_size: quoted(render, "size").to_string(),
    };
    let all = [
        &facts.bucket,
        &facts.prefix,
        &facts.region,
        &facts.storage_class,
        &facts.storage_size,
    ];
    ensure!(
        !all.iter().any(|fact| fact.is_empty()),
        "the render lacks a bucket, prefix, region or storage"
    );
    // The example's README says its storage is the deployment's: here, the chart's default.
    for (what, key, value) in [
        ("size", "size", &facts.storage_size),
        ("class", "storageClass", &facts.storage_class),
    ] {
        ensure!(
            has(restore, &format!("    {key}: {value}")),
            "examples/restore-cluster.yaml does not have the storage {what} of the render ({value}): it would not be applied as written"
        );
    }
    ensure!(
        has(restore, &format!("  name: {RESTORED}")),
        "examples/restore-cluster.yaml is not the cluster {RESTORED}"
    );
    ensure!(
        !restore.lines().any(|l| l.starts_with("  plugins:")),
        "examples/restore-cluster.yaml has a plugins entry: a restored cluster must not archive"
    );
    Ok(facts)
}

fn restore_file() -> PathBuf {
    chart().join("examples/restore-cluster.yaml")
}

fn objects(ns: &str) -> Result<(String, Facts)> {
    let render = render_objects(ns)?;
    let restore = fs::read_to_string(restore_file()).context("read the restore's example")?;
    let facts = check_render(&render, &restore)?;
    Ok((render, facts))
}

pub fn render_only() -> Result<()> {
    need(&["helm"])?;
    let (render, facts) = objects(&namespace(&SCENARIO)?)?;
    print!("{render}");
    eprintln!("ok   the render is the Cluster, the ObjectStore and the ScheduledBackup; {facts}");
    Ok(())
}

fn diagnostics(lab: &Lab) {
    let ours = |args: &[&str], keep| lab.asks("", args, keep);
    let yaml = |object: String, keep| ours(&["get", &object, "-o", "yaml"], keep);
    let pods = |cluster: &str| {
        let label = format!("cnpg.io/cluster={cluster}");
        ours(
            &[
                "logs",
                "-l",
                &label,
                "--all-containers",
                "--prefix",
                "--tail=120",
            ],
            0,
        )
    };
    let all = format!("{CLUSTERS},{STORES},{SCHEDULES},{BACKUPS},pods,jobs,pvc");
    let events = ["get", "events", "--sort-by=.lastTimestamp"];
    lab.group(
        "what the cluster says",
        vec![
            ours(&["get", &all, "-o", "wide"], 0),
            yaml(format!("{CLUSTERS}/{DB}"), 130),
            yaml(format!("{STORES}/{DB}"), 60),
            yaml(format!("{CLUSTERS}/{RESTORED}"), 100),
            ours(&events, 60),
        ],
    );
    lab.group(
        "the database pods (Postgres and the plugin's sidecar) and the restore's job",
        vec![pods(DB), pods(RESTORED)],
    );
    let operators = |args: &[&str], keep| lab.asks(OPERATORS, args, keep);
    lab.group(
        "the operator and the plugin",
        vec![
            operators(
                &[
                    "get",
                    "pods,deployments,services,certificates",
                    "-o",
                    "wide",
                ],
                0,
            ),
            operators(&["logs", "deployment/cnpg-cloudnative-pg", "--tail=150"], 0),
            operators(&["logs", "deployment/plugin-barman-cloud", "--tail=150"], 0),
            operators(&events, 30),
        ],
    );
    lab.group(
        "cert-manager",
        vec![lab.asks(CERT_MANAGER, &["get", "pods", "-o", "wide"], 0)],
    );
    lab.group(
        "RustFS and its bucket",
        vec![
            ours(&["logs", "deployment/rustfs", "--tail=60"], 0),
            ours(&["logs", "job/rustfs-bucket", "--tail=20"], 0),
        ],
    );
}

/// The schedule (its Backups go with it), then the clusters and the store.
fn drain(lab: &Lab) {
    lab.delete_all(SCHEDULES, 60);
    lab.delete_all(CLUSTERS, 180);
    lab.delete_all(BACKUPS, 60);
    lab.delete_all(STORES, 60);
}

/// Refuses an image of UPSTREAM that is not the one compose.yaml runs.
fn rustfs_image() -> Result<String> {
    let image = pin(PINS, "rustfs_image")?;
    let compose = fs::read_to_string(root().join("compose.yaml")).context("read compose.yaml")?;
    let line = format!("image: &rustfs-image {image}");
    ensure!(
        compose.lines().any(|l| l.ends_with(&line)),
        "UPSTREAM's rustfs_image is not the one compose.yaml's service rustfs runs ({image}): move them together"
    );
    Ok(image)
}

/// ListObjectsV2 from inside the RustFS pod, with the pod's own credentials (SigV4 with the image's
/// curl, as the bucket Job does; at most 1000 keys).
struct Bucket<'a> {
    lab: &'a Lab,
    facts: &'a Facts,
}

impl Bucket<'_> {
    /// The XML of the listing. The script is the pod's own: its `$1`.. are the arguments after `sh`.
    fn list(&self, prefix: &str, delimiter: Option<&str>) -> Result<String> {
        const LIST: &str = r#"
      printf "user = \"%s:%s\"\n" "$RUSTFS_ACCESS_KEY" "$RUSTFS_SECRET_KEY" |
        curl -fsS -K - --aws-sigv4 "aws:amz:$1:s3" -G "http://127.0.0.1:9000/$2" --data-urlencode "list-type=2" --data-urlencode "prefix=$3""#;
        const FOLDERS: &str = r#" --data-urlencode "delimiter=$4""#;
        let script = match delimiter {
            Some(_) => format!("{LIST}{FOLDERS}"),
            None => LIST.to_string(),
        };
        let cmd = self
            .lab
            .kubectl()
            .args(["exec", "deploy/rustfs", "-c", "rustfs", "--", "sh", "-c"])
            .args([&script, "sh", &self.facts.region, &self.facts.bucket])
            .arg(prefix)
            .args(delimiter);
        must(cmd, "cannot list the bucket")
    }

    fn keys(&self, prefix: &str) -> Result<Vec<String>> {
        Ok(between(&self.list(prefix, None)?, "<Key>", "</Key>"))
    }

    /// The folders directly under the prefix, with the trailing slash.
    fn folders(&self, prefix: &str) -> Result<Vec<String>> {
        let xml = self.list(prefix, Some("/"))?;
        Ok(between(&xml, "<CommonPrefixes><Prefix>", "</Prefix>"))
    }
}

fn between(text: &str, open: &str, close: &str) -> Vec<String> {
    text.split(open)
        .skip(1)
        .filter_map(|rest| Some(rest.split_once(close)?.0.to_string()))
        .collect()
}

/// Whether the object of the bucket is of the segment (`.../<segment>` or `.../<segment>.<suffix>`).
fn of_segment(key: &str, segment: &str) -> bool {
    key.rsplit('/')
        .next()
        .and_then(|name| name.strip_prefix(segment))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Writes a thread as the owner of the database.
fn insert_thread(lab: &Lab, n: u8, title: &str) -> Result<()> {
    as_owner(
        lab,
        DB,
        &format!(
            "INSERT INTO threads (id, owner, title, agent_id, state, version, created_at, updated_at, rail_rank) VALUES ('00000000-0000-4000-8000-00000000e2e{n}', 'backup-e2e', '{title}', 'chat', 'done', 1, now(), now(), '00000000000{n}h');\n"
        ),
    )
}

/// Empty as `name`.
fn or<'a>(value: &'a str, name: &'a str) -> &'a str {
    if value.is_empty() { name } else { value }
}

fn wait_ready(lab: &Lab, cluster: &str, limit: u64, what: &str) -> Result<()> {
    let object = format!("{CLUSTERS}/{cluster}");
    until(limit, EVERY, &format!("{what} to be Ready"), || {
        let ready = lab.condition(&object, "Ready");
        let phase = lab.field(&object, ".status.phase");
        let pod = primary(lab, cluster);
        Ok((
            ready == "True" && !pod.is_empty(),
            format!(
                "Ready={} phase={} primary={}",
                or(&ready, "unset"),
                or(&phase, "unset"),
                or(&pod, "none")
            ),
        ))
    })
}

fn wait_condition(lab: &Lab, condition: &str, limit: u64) -> Result<()> {
    let object = format!("{CLUSTERS}/{DB}");
    until(
        limit,
        EVERY,
        &format!("the Cluster condition {condition} to be True"),
        || {
            let status = lab.condition(&object, condition);
            Ok((
                status == "True",
                format!("{condition}={}", or(&status, "unset")),
            ))
        },
    )
}

/// The names of the init containers and containers of a cluster's primary. The plugin's sidecar is a
/// native one: an init container whose restartPolicy is Always (plugin v0.15.1,
/// internal/cnpgi/operator/lifecycle.go).
fn containers_of(lab: &Lab, cluster: &str) -> Result<String> {
    jq(
        &["[(.spec.initContainers // [])[].name, .spec.containers[].name] | join(\" \")"],
        &lab.json(&["pod", &primary(lab, cluster)])?,
    )
}

/// What a jq program says of the Backups the schedule made.
fn backups(lab: &Lab, program: &str) -> Result<String> {
    let label = format!("cnpg.io/scheduled-backup={DB}");
    jq(&[program], &lab.json(&[BACKUPS, "-l", &label])?)
}

fn run(lab: &Lab) -> Result<()> {
    let image = rustfs_image()?;
    let (access_key, secret_key) = (format!("bkacc{}", random_hex(8)?), random_hex(24)?);
    lab.secret(&access_key)?;
    lab.secret(&secret_key)?;

    step("0. the charts, with the checksums of UPSTREAM");
    let cert_manager = lab.download(PINS, "cert_manager_chart", "cert-manager.tgz")?;
    let operator = lab.download(PINS, "cnpg_chart", "cloudnative-pg.tgz")?;
    let plugin = lab.download(PINS, "plugin_chart", "plugin-barman-cloud.tgz")?;
    let (render, facts) = objects(&lab.ns)?;
    ok(format!(
        "the chart's render is the Cluster, the ObjectStore and the ScheduledBackup ({facts})"
    ));

    step(
        "1. namespaces, a storage class, cert-manager, the CloudNativePG operator and the barman-cloud plugin",
    );
    lab.make_namespaces()?;
    lab.storage_class(&facts.storage_class)?;
    let crds = ["--set", "crds.enabled=true"];
    lab.install("cert-manager", &cert_manager, CERT_MANAGER, &crds)?;
    ok(format!(
        "cert-manager {} is installed in {} (its webhook answered the chart's startup check)",
        pin(PINS, "cert_manager_version")?,
        lab.space(CERT_MANAGER)
    ));
    install_operator(lab, &operator)?;
    lab.install("plugin-barman-cloud", &plugin, OPERATORS, &[])?;
    ok(format!(
        "the barman-cloud plugin {} runs in {}",
        lab.image_of(OPERATORS, "plugin-barman-cloud")?,
        lab.space(OPERATORS)
    ));
    established(
        lab,
        &[CLUSTERS, BACKUPS, SCHEDULES, STORES],
        "the CRDs of the operator and the plugin are not established",
    )?;
    ok("the CRDs Cluster, Backup, ScheduledBackup and ObjectStore are established");

    step(&format!(
        "2. RustFS, its bucket {} and the credentials",
        facts.bucket
    ));
    rustfs(lab, &facts, &image, &access_key, &secret_key)?;

    step("3. the chart's database objects, applied");
    lab.apply(&[&lab.write("db-objects.yaml", &render)?])?;
    ok(format!(
        "the Cluster {DB}, the ObjectStore {DB} and the ScheduledBackup {DB} are applied (the operator's webhook and the CRDs' schemas accepted them)"
    ));
    let cluster = format!("{CLUSTERS}/{DB}");
    let limit = seconds("CLUSTER_TIMEOUT_SECS", 480)?;
    wait_ready(lab, DB, limit, &format!("the cluster {DB}"))?;
    ok(format!(
        "the cluster {DB} is Ready ({}, primary {})",
        lab.field(&cluster, ".status.image"),
        primary(lab, DB)
    ));
    ensure!(
        lab.field(&cluster, ".spec.plugins[0].name") == "barman-cloud.cloudnative-pg.io",
        "the Cluster has no plugin entry for barman-cloud.cloudnative-pg.io"
    );
    let containers = containers_of(lab, DB)?;
    ensure!(
        containers.split(' ').any(|c| c == "plugin-barman-cloud"),
        "the database pod has no plugin-barman-cloud sidecar (containers: {containers})"
    );
    ok(format!(
        "the database pod has the plugin's sidecar (containers: {containers})"
    ));

    step("4. the schema and a thread");
    let tables = migrate(lab)?;
    insert_thread(lab, 1, TITLE_A)?;
    ok(format!("a thread written: '{TITLE_A}'"));
    // The base backup that proves the first thread must START after it: the Backups that exist now do
    // not count.
    let known = backups(lab, ".items[].metadata.name")?;
    let switched = query(lab, DB, SEGMENT)?;
    ok(format!(
        "the WAL segment {switched} is switched, so that it is archived"
    ));

    let bucket = Bucket { lab, facts: &facts };
    let wal_timeout = seconds("WAL_TIMEOUT_SECS", 180)?;
    step("5. archiving, a base backup, the bucket");
    base_backup(&bucket, &known, wal_timeout)?;
    step("6. a thread after the base backup: only the WAL has it");
    after_the_backup(&bucket, wal_timeout)?;
    step("7. the restore: examples/restore-cluster.yaml, as written");
    restore(lab, &tables)?;
    step("8. the restore archives nothing");
    archives_nothing(&bucket)?;

    step("9. the credentials are in no log and in no object");
    let objects =
        format!("{CLUSTERS},{STORES},{SCHEDULES},{BACKUPS},pods,jobs,deployments,services,events");
    let lines = lab.no_credential_in(SCENARIO.spaces, &objects)?;
    ok(format!(
        "the access key and the secret key are in no log of the three namespaces and in no object of {} ({lines} lines read)",
        lab.ns
    ));
    println!(
        "\nBACKUP E2E OK: the database was backed up to S3 (base backup and WAL) and examples/restore-cluster.yaml brought it back, rows from the base backup and from the WAL"
    );
    Ok(())
}

/// RustFS with its bucket, and its credentials in its own Secret and in the one the ObjectStore names.
fn rustfs(lab: &Lab, facts: &Facts, image: &str, access: &str, secret: &str) -> Result<()> {
    let access = lab.write("access-key", access)?;
    let secret = lab.write("secret-key", secret)?;
    // The second is what the chart's ExternalSecret would have made (templates/cnpg-backup.yaml).
    for (name, id, key) in [
        (
            "rustfs-credentials",
            "RUSTFS_ACCESS_KEY",
            "RUSTFS_SECRET_KEY",
        ),
        (CREDENTIALS, "ACCESS_KEY_ID", "ACCESS_SECRET_KEY"),
    ] {
        let create = lab
            .kubectl()
            .args(["create", "secret", "generic", name])
            .arg(format!("--from-file={id}={}", access.display()))
            .arg(format!("--from-file={key}={}", secret.display()));
        must(create, &format!("cannot make the Secret {name}"))?;
    }
    lab.label(&["secret", "rustfs-credentials", CREDENTIALS])?;
    let template = chart().join("tests/backup-e2e/rustfs.yaml");
    let objects = fs::read_to_string(template)
        .context("read rustfs.yaml")?
        .replace("__RUSTFS_IMAGE__", image)
        .replace("__BUCKET__", &facts.bucket)
        .replace("__REGION__", &facts.region);
    lab.apply(&[&lab.write("rustfs.yaml", &objects)?])?;
    lab.rollout("", "rustfs", 240, "RustFS did not become ready")?;
    until(
        240,
        EVERY,
        "the Job rustfs-bucket to make the bucket",
        || {
            let succeeded = lab.field("job/rustfs-bucket", ".status.succeeded");
            let failed = lab.field("job/rustfs-bucket", ".status.failed");
            Ok((
                succeeded == "1",
                format!(
                    "succeeded={} failed={}",
                    or(&succeeded, "0"),
                    or(&failed, "0")
                ),
            ))
        },
    )?;
    ok(format!(
        "RustFS runs ({image}) and the bucket {} is there",
        facts.bucket
    ));
    Ok(())
}

/// Applies the store's migrations in the order of their names; how many tables there are then.
fn migrate(lab: &Lab) -> Result<String> {
    let dir = root().join("orchestrator/crates/store-postgres/migrations");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "sql"))
        .collect();
    files.sort();
    ensure!(!files.is_empty(), "no migration in {}", dir.display());
    for file in &files {
        let sql = fs::read_to_string(file)?;
        as_owner(lab, DB, &sql).with_context(|| format!("migration {} failed", file.display()))?;
    }
    let tables = count_tables(lab, DB)?;
    ok(format!(
        "{} migrations applied in order as the owner orchestrator ({tables} tables; {})",
        files.len(),
        query(lab, DB, "SHOW server_version")?
    ));
    Ok(tables)
}

fn count_tables(lab: &Lab, cluster: &str) -> Result<String> {
    query(
        lab,
        cluster,
        "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'",
    )
}

fn base_backup(bucket: &Bucket, known: &str, wal_timeout: u64) -> Result<()> {
    let lab = bucket.lab;
    wait_condition(lab, "ContinuousArchiving", wal_timeout)?;
    ok(
        "the Cluster's ContinuousArchiving is True (set by the instance manager after each wal-archive run that did not fail; here that run is the plugin's upload, which the WAL objects of the bucket prove below)",
    );
    let mut backup = String::new();
    until(
        seconds("BACKUP_TIMEOUT_SECS", 420)?,
        EVERY,
        &format!(
            "a Backup of the ScheduledBackup {DB}, made after the first thread, to be completed"
        ),
        || {
            let saw = backups(
                lab,
                r#".items[] | "\(.metadata.name) \(.status.phase // "no phase") \(.status.error // "")""#,
            )?;
            let completed = backups(
                lab,
                r#".items[] | select(.status.phase == "completed") | .metadata.name"#,
            )?;
            backup = new_one(&completed, known).to_string();
            Ok((!backup.is_empty(), saw))
        },
    )?;
    let json = lab.json(&[&format!("{BACKUPS}/{backup}")])?;
    let method = jq(&[".spec.method"], &json)?;
    ensure!(
        method == "plugin",
        "the Backup {backup} was not made by the plugin: method {method}"
    );
    ensure!(
        jq(&[".spec.cluster.name"], &json)? == DB,
        "the Backup {backup} is not of the cluster {DB}"
    );
    let id = jq(&[r#".status.backupId // """#], &json)?;
    ensure!(!id.is_empty(), "the Backup {backup} has no backupId");
    ok(format!(
        "the Backup {backup} (method plugin, backup id {id}) is completed; it started after the first thread was written ({})",
        jq(&[".status.startedAt"], &json)?
    ));
    wait_condition(lab, "LastBackupSucceeded", 60)?;
    ok("the Cluster's LastBackupSucceeded is True");
    let store = format!("{STORES}/{DB}");
    until(
        90,
        EVERY,
        "the ObjectStore's status.serverRecoveryWindow to name a first recoverability point and a last good backup",
        || {
            let window = jq(
                &[
                    "--arg",
                    "s",
                    DB,
                    r#".status.serverRecoveryWindow[$s] | "\(.firstRecoverabilityPoint // "") \(.lastSuccessfulBackupTime // "")""#,
                ],
                &lab.json(&[&store])?,
            )?;
            Ok((
                window.split_whitespace().count() == 2,
                format!("serverRecoveryWindow[{DB}] = \"{window}\""),
            ))
        },
    )?;
    ok(format!(
        "the ObjectStore says what can be restored: {}",
        jq(
            &["-c", "--arg", "s", DB, ".status.serverRecoveryWindow[$s]"],
            &lab.json(&[&store])?
        )?
    ));
    let source = format!("{}/{DB}", bucket.facts.prefix);
    let base = format!("{source}/base/");
    let folder = format!("{base}{id}/");
    until(
        60,
        EVERY,
        &format!("the base backup {id} in the bucket under {base}"),
        || {
            let folders = bucket.folders(&base)?;
            Ok((
                folders.contains(&folder),
                format!("folders under {base}: {}", folders.join(" ")),
            ))
        },
    )?;
    let keys = bucket.keys(&folder)?;
    ensure!(
        keys.iter().any(|key| key.ends_with("/backup.info")),
        "the base backup {id} has no backup.info in the bucket; its objects: {}",
        keys.join(" ")
    );
    ok(format!(
        "the bucket holds the base backup: {} objects under {folder} (backup.info among them)",
        keys.len()
    ));
    let wals = format!("{source}/wals/");
    let segments = bucket.keys(&wals)?.len();
    ensure!(segments > 0, "the bucket holds no WAL under {wals}");
    ok(format!(
        "the bucket holds WAL: {segments} objects under {wals}"
    ));
    Ok(())
}

/// The first line of `names` that is not a line of `known`, empty when there is none.
fn new_one<'a>(names: &'a str, known: &str) -> &'a str {
    names
        .lines()
        .find(|name| !has(known, name))
        .unwrap_or_default()
}

fn after_the_backup(bucket: &Bucket, wal_timeout: u64) -> Result<()> {
    let lab = bucket.lab;
    // The newest base backup is the one a restore starts from: stop the schedule, and wait until no
    // backup runs or waits.
    lab.k(
        &[
            "patch",
            &format!("{SCHEDULES}/{DB}"),
            "--type=merge",
            "-p",
            r#"{"spec":{"suspend":true}}"#,
        ],
        "cannot suspend the schedule",
    )?;
    let none_runs = || {
        let active = backups(
            lab,
            r#"[.items[] | select((.status.phase // "pending") | IN("pending", "started", "running", "finalizing"))] | length"#,
        )?;
        Ok((
            active == "0",
            format!("backups running or waiting: {active}"),
        ))
    };
    sleep(Duration::from_secs(5));
    until(
        180,
        EVERY,
        "no Backup to be running or waiting after the schedule was suspended",
        none_runs,
    )?;
    sleep(Duration::from_secs(5));
    until(
        60,
        EVERY,
        "no Backup to be running or waiting (second look)",
        none_runs,
    )?;
    let newest = backups(
        lab,
        r#"[.items[] | select(.status.phase == "completed")] | sort_by(.status.stoppedAt) | last | .metadata.name"#,
    )?;
    ok(format!(
        "the schedule is suspended; the newest completed Backup, the one a restore starts from, is {newest}"
    ));
    insert_thread(lab, 2, TITLE_B)?;
    let segment = query(lab, DB, SEGMENT)?;
    ok(format!(
        "a second thread written: '{TITLE_B}'; its WAL segment is {segment}, switched"
    ));
    until(
        wal_timeout,
        EVERY,
        &format!("PostgreSQL to have archived the segment {segment}"),
        || {
            let archived = query(
                lab,
                DB,
                &format!(
                    "SELECT coalesce(last_archived_wal, '') COLLATE \"C\" >= '{segment}' FROM pg_stat_archiver"
                ),
            )?;
            let archiver = query(
                lab,
                DB,
                "SELECT archived_count, failed_count, coalesce(last_archived_wal, 'none') FROM pg_stat_archiver",
            )?;
            Ok((
                archived == "t",
                format!(
                    "segment {segment} archived (or a later one): {archived}; archived_count, failed_count, last_archived_wal: {archiver}"
                ),
            ))
        },
    )?;
    let mut found = String::new();
    until(
        60,
        EVERY,
        &format!("the segment {segment} in the bucket"),
        || {
            let keys = bucket.keys(&format!("{}/{DB}/wals/", bucket.facts.prefix))?;
            let of_it: Vec<&str> = keys
                .iter()
                .map(String::as_str)
                .filter(|key| of_segment(key, &segment))
                .collect();
            found = of_it.join(" ");
            Ok((
                !of_it.is_empty(),
                format!("WAL objects: {}", keys.join(" ")),
            ))
        },
    )?;
    ok(format!(
        "the segment {segment} is archived: pg_stat_archiver and the bucket say it ({found})"
    ));
    Ok(())
}

fn restore(lab: &Lab, tables: &str) -> Result<()> {
    lab.apply(&[&restore_file()])?;
    let limit = seconds("RESTORE_TIMEOUT_SECS", 600)?;
    wait_ready(
        lab,
        RESTORED,
        limit,
        &format!("the restored cluster {RESTORED}"),
    )?;
    ok(format!(
        "the cluster {RESTORED} is Ready ({})",
        lab.field(&format!("{CLUSTERS}/{RESTORED}"), ".status.phase")
    ));
    // The plugin puts its sidecar in the pod of a cluster that only RECOVERS from a store until the
    // cluster has a primary, and CloudNativePG then rolls the pod to drop it (plugin v0.15.1,
    // internal/cnpgi/operator/lifecycle.go, shouldInjectBarmanSidecar: read, not run), so the cluster may
    // restart once after it was first Ready: what is asked of it below is asked until it answers.
    until(
        180,
        EVERY,
        "SELECT title FROM threads on the restored cluster to return both titles",
        || {
            let titles = query(
                lab,
                RESTORED,
                "SET ROLE orchestrator; SELECT title FROM threads ORDER BY id",
            )?;
            Ok((titles == format!("{TITLE_A}\n{TITLE_B}"), titles))
        },
    )?;
    ok(format!(
        "SELECT title FROM threads, as the owner, on the restored cluster: '{TITLE_A}' (from the base backup) and '{TITLE_B}' (from the WAL)"
    ));
    until(
        60,
        EVERY,
        "the restored database to have the source's tables, owned by orchestrator",
        || {
            let got = count_tables(lab, RESTORED)?;
            let owner = query(
                lab,
                RESTORED,
                "SELECT tableowner FROM pg_tables WHERE schemaname = 'public' AND tablename = 'threads'",
            )?;
            Ok((
                got == tables && owner == "orchestrator",
                format!("tables {got} (the source has {tables}), owner of threads: {owner}"),
            ))
        },
    )?;
    ok(format!(
        "the restored database has the {tables} tables of the source, owned by orchestrator"
    ));
    let containers = containers_of(lab, RESTORED).unwrap_or_default();
    note(format!(
        "the restored primary's containers now (information only): {}",
        or(&containers, "none read")
    ));
    Ok(())
}

fn archives_nothing(bucket: &Bucket) -> Result<()> {
    let lab = bucket.lab;
    let restored = format!("{CLUSTERS}/{RESTORED}");
    ensure!(
        lab.field(&restored, ".spec.plugins").is_empty(),
        "the restored Cluster has a plugins entry"
    );
    let under = format!("{}/", bucket.facts.prefix);
    let source = format!("{under}{DB}/");
    let only_the_source = |what: &str| -> Result<()> {
        let folders = bucket.folders(&under)?;
        ensure!(
            folders == [source.as_str()],
            "{what}: folders under {under} are '{}', expected only {source}",
            folders.join(" ")
        );
        Ok(())
    };
    only_the_source("the bucket has a server folder besides the source's after the restore")?;
    until(120, EVERY, "a WAL switch on the restored cluster", || {
        Ok((true, query(lab, RESTORED, SEGMENT)?))
    })?;
    sleep(Duration::from_secs(30));
    only_the_source("the restored cluster wrote to the bucket")?;
    // Not the condition ContinuousArchiving: the instance manager sets it True after every run of
    // `wal-archive` that does not fail, and for a cluster with no archiver configured that run does
    // nothing and succeeds (CloudNativePG v1.30.1, pkg/management/postgres/archiver/archiver.go, "Backup
    // not configured, skip WAL archiving"; internal/cmd/manager/walarchive/cmd.go), so the restored
    // cluster says True and archives nothing. The bucket is the proof.
    note(format!(
        "the restored cluster's ContinuousArchiving (information only, True after any wal-archive run that did nothing): {}",
        lab.condition(&restored, "ContinuousArchiving")
    ));
    ok(format!(
        "after a WAL switch on the restored cluster and 30 s the bucket still holds one server folder, {source}: the restore archived nothing"
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RENDER: &str = r#"---
apiVersion: postgresql.cnpg.io/v1
kind: Cluster
metadata:
  name: another-agentic-db
spec:
  plugins:
    - parameters:
        barmanObjectName: another-agentic-db
  storage:
    size: "10Gi"
    storageClass: "longhorn"
---
kind: ObjectStore
spec:
    destinationPath: "s3://b/p/q"
      accessKeyId:
        name: another-agentic-db-backup
        key: ACCESS_KEY_ID
      secretAccessKey:
        name: another-agentic-db-backup
        key: ACCESS_SECRET_KEY
      env:
        - name: AWS_DEFAULT_REGION
          value: "eu"
---
kind: ScheduledBackup
"#;
    const RESTORE: &str =
        "  name: another-agentic-db-restore\n    size: 10Gi\n    storageClass: longhorn\n";

    #[test]
    fn the_facts_are_read_from_the_render() -> Result<()> {
        let facts = check_render(RENDER, RESTORE)?;
        assert_eq!(
            facts.to_string(),
            "bucket b, prefix p/q, region eu, storage 10Gi longhorn"
        );
        Ok(())
    }

    #[test]
    fn a_render_that_cannot_be_restored_as_written_is_refused() {
        let refusal = |render: &str, restore: &str| {
            check_render(render, restore)
                .map(|f| f.to_string())
                .unwrap_or_else(|e| e.to_string())
        };
        for (from, to, why) in [
            ("kind: ScheduledBackup", "", "not exactly three objects"),
            ("ACCESS_SECRET_KEY", "OTHER", "the key ACCESS_SECRET_KEY"),
            ("s3://b/p/q", "s3://b", "no bucket and prefix"),
            ("value: \"eu\"", "", "lacks a bucket, prefix, region"),
            ("10Gi", "20Gi", "the storage size of the render (20Gi)"),
            ("barmanObjectName", "x", "plugin entry does not name"),
        ] {
            let said = refusal(&RENDER.replace(from, to), RESTORE);
            assert!(said.contains(why), "{why}: {said}");
        }
        let archives = format!("{RESTORE}  plugins:\n");
        assert!(refusal(RENDER, &archives).contains("must not archive"));
    }

    #[test]
    fn a_listing_gives_its_keys_and_its_folders() {
        let xml = "<Prefix>p/</Prefix><Key>p/a</Key><Key>p/b</Key><CommonPrefixes><Prefix>p/c/</Prefix></CommonPrefixes>";
        assert_eq!(between(xml, "<Key>", "</Key>"), ["p/a", "p/b"]);
        assert_eq!(
            between(xml, "<CommonPrefixes><Prefix>", "</Prefix>"),
            ["p/c/"]
        );
    }

    #[test]
    fn a_segment_is_its_whole_name() {
        assert!(of_segment("p/wals/0001/000A", "000A"));
        assert!(of_segment("p/wals/0001/000A.gz", "000A"));
        assert!(!of_segment("p/wals/0001/000AB", "000A"));
        assert!(!of_segment("p/000A/other", "000A"));
    }

    #[test]
    fn a_backup_that_was_there_before_does_not_count() {
        assert_eq!(new_one("a\nab\n", "a\nb"), "ab");
        assert_eq!(new_one("a", "a\nb"), "");
        assert_eq!(new_one("a", ""), "a");
    }
}
