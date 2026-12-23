//! `cargo xtask cluster pooler-e2e`: the database scaled out (issue #290; deploy/chart/README.md
//! "Scaling the database"). Does what the chart renders for `database.instances: 3` and
//! `database.pooler.enabled` run, and does the orchestrator, started with the chart's own configuration,
//! migrate through the database itself (`database.directUrl`) and carry its requests through the pooler
//! (`database.url`)? Everything is real but the identity provider and the agent: CloudNativePG, its
//! Pooler (PgBouncer) and the orchestrator image the chart pins. The chart's own files are applied, with
//! the values of deploy/chart/tests/pooler-e2e/values.yaml. `pooler-e2e render` needs only helm: it
//! prints the objects and checks them. In order:
//! 0. the pins, the render, and that the orchestrator image the chart pins is at or after the commit that
//!    has `database.directUrl` (git, when the history is there). [`check_render`] says what the render is;
//! 1. the CloudNativePG operator (its chart pinned in backup-e2e/UPSTREAM), a StorageClass of the chart's
//!    default name;
//! 2. the Cluster is Ready with 3 instances (the primary streams to two replicas, every pod has the
//!    resources asked) and the Pooler's two pods are ready, with the resources asked, a Service named like
//!    it, and (when the pod lets it be read) a pgbouncer.ini in transaction mode with
//!    max_prepared_statements 200; its PgBouncer is 1.21 or later;
//! 3. the stand-ins: a mock OpenID Connect issuer (dev/mock-oidc), a WireMock A2A agent
//!    (dev/wiremock/agent, the dev stack's `mock-agent`), a pod with curl;
//! 4. the orchestrator: the chart's ConfigMap (with ONLY `server.environment` and `auth.jwt.issuer`
//!    changed, because the issuer is http in a cluster with no certificate authority), ServiceAccount,
//!    Service, claim and Deployment; a sampler on the primary records the sessions of the database while it
//!    boots; the Deployment rolls out (its readiness probe is /readyz: 503 until the database answers and
//!    the issuer's keys are fetched); /healthz and /readyz answer 200; the orchestrator logged that
//!    `database.directUrl` is set;
//! 5. a request through the stack, on the RPC wire (ADR 0125) by orchestrator/crates/pooler-e2e (the
//!    generated SDK, compact CBOR, reached through a port-forward): `getMe`, `runAgent` to RUN_FINISHED,
//!    the thread ends `done`, `patchThread` changes its title, `getThread` and `listThreads` read it back,
//!    the export holds the person's message, the primary and both replicas hold the row;
//! 6. who connected: every session from the orchestrator's pod address is the wakeup's `LISTEN`; the
//!    sessions from the pooler pods' addresses are the requests, and none of them ran a migration (sampled
//!    while it booted); the pooler's counters of transactions and of prepared statements for the database
//!    `orchestrator` rose; its pool mode for that database is transaction (metric value 2);
//! 7. the run's password and secrets are in no ConfigMap, Deployment, pod, event or log.
//!
//! What it does NOT prove: the netcup cluster (its CloudNativePG version, its storage, Argo CD), a
//! failover (the primary is never killed), a real load or a count of connections under one
//! (`default_pool_size` and `max_connections` are documented, not measured), the agents' own databases,
//! the backups beside three instances, the production check of the issuer, PgBouncer versions other than
//! the operator's default. The sampling of the boot is evidence only: when it misses the migration (a
//! second long) the scenario says so and relies on the orchestrator's log line and on the listener.
//!
//! It runs only on a throwaway cluster that reaches docker.io, ghcr.io, quay.io and github.com, with room
//! for three PostgreSQL pods that ask for 500m CPU and 1Gi each (a four-core node): see
//! [`super::throwaway`]. Needs kubectl, helm (3.19), jq, curl, openssl, tar, sha256sum (or shasum) and the
//! client of step 5 (`cargo build --release --locked -p orch-pooler-e2e` in orchestrator/). Variables:
//! `POOLER_E2E_NAMESPACE` (pooler-e2e; the operator goes in `<it>-operators`),
//! `POOLER_E2E_ALLOW_ANY_CONTEXT`, `HELM_TIMEOUT` (8m), `CLUSTER_TIMEOUT_SECS` (720),
//! `POOLER_TIMEOUT_SECS` (300), `ORCHESTRATOR_TIMEOUT_SECS` (420), `POOLER_E2E_CLIENT`,
//! `POOLER_E2E_FORWARD_PORT` (18080).

use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};

use super::Proc;
use super::postgres::{
    CLUSTERS, DB, EVERY, OPERATORS, PINS, established, install_operator, primary, rows, session,
};
use super::throwaway::{
    Lab, Scenario, chart, has, head, holds, jq, kinds, must, namespace, need, note, ok, pin,
    quoted, random_hex, render, seconds, step, until, var,
};
use crate::util::{is_executable, root};

pub const SCENARIO: Scenario = Scenario {
    name: "pooler-e2e",
    var: "POOLER_E2E",
    does: "installs a Helm release, applies CRDs and deletes namespaces",
    spaces: &["", OPERATORS],
    groups: &["postgresql.cnpg.io"],
    whose: "CloudNativePG",
    refused: "this scenario installs the operator itself and deletes its CRDs when it ends, so it needs a cluster that has none (kind delete cluster, kind create cluster)",
    helm_timeout: "8m",
    diagnostics,
    drain: |lab| {
        lab.delete_all(POOLERS, 90);
        lab.delete_all(CLUSTERS, 240);
    },
    run,
};

const POOLERS: &str = "poolers.postgresql.cnpg.io";
const POOLER: &str = "another-agentic-db-pooler";
const ORCHESTRATOR: &str = "another-agentic-orchestrator";
/// The pooler's pods carry the label cnpg.io/cluster too (pkg/specs/pgbouncer/deployments.go): the
/// database's pods are the ones whose podRole is instance.
const DB_PODS: &str = "cnpg.io/cluster=another-agentic-db,cnpg.io/podRole=instance";
const POOLER_PODS: &str = "cnpg.io/poolerName=another-agentic-db-pooler";
const TRANSACTIONS: &str = "cnpg_pgbouncer_stats_total_xact_count";
const PARSED: &str = "cnpg_pgbouncer_stats_total_client_parse_count";
const TEXT: &str = "pooler e2e: hello through PgBouncer";
const TITLE: &str = "pooler e2e: renamed";

/// The objects the scenario applies, each a template of the chart.
struct Objects {
    cluster: String,
    pooler: String,
    configmap: String,
    deployment: String,
    service: String,
    pvc: String,
    service_account: String,
}

impl Objects {
    fn render(ns: &str) -> Result<Self> {
        let values = chart().join("tests/pooler-e2e/values.yaml");
        let one = |template: &str| {
            render(
                ns,
                &[
                    "-f".to_string(),
                    values.display().to_string(),
                    "--show-only".to_string(),
                    format!("templates/{template}.yaml"),
                ],
            )
        };
        let objects = Self {
            cluster: one("cnpg-clusters")?,
            pooler: one("cnpg-pooler")?,
            configmap: one("orchestrator-configmap")?,
            deployment: one("orchestrator-deployment")?,
            service: one("orchestrator-service")?,
            pvc: one("orchestrator-pvc")?,
            service_account: one("orchestrator-serviceaccount")?,
        };
        check_render(ns, &objects)?;
        Ok(objects)
    }
}

/// What the rest of the scenario depends on is in the render: a Cluster of 3 instances with the
/// documented resources, a Pooler (type rw, poolMode transaction, max_prepared_statements 200) of 2 pods,
/// a ConfigMap whose `database.url` and `database.directUrl` are `{ env }` references, and a Deployment
/// that composes the two URLs from the app Secret's keys, with the pooler's Service host in the one and
/// the cluster's `-rw` host in the other, and mounts no `uri` file.
fn check_render(ns: &str, objects: &Objects) -> Result<()> {
    let Objects {
        cluster,
        pooler,
        configmap,
        deployment,
        ..
    } = objects;
    ensure!(
        has(cluster, &format!("  name: {DB}")),
        "the Cluster is not named {DB}"
    );
    ensure!(
        has(cluster, "  instances: 3"),
        "the Cluster does not have instances: 3"
    );
    for line in ["cpu: 500m", "memory: 1Gi", "memory: 2Gi"] {
        ensure!(
            has(cluster, &format!("      {line}")),
            "the Cluster's resources lack the line {line}"
        );
    }
    let made = kinds(cluster);
    ensure!(
        made.len() == 1,
        "cnpg-clusters.yaml is not one object (the values have no chat agent and no coder, so no Database): {}",
        made.join(" ")
    );
    ensure!(
        has(pooler, &format!("  name: {POOLER}")),
        "the Pooler is not named {POOLER}"
    );
    for line in [
        "kind: Pooler",
        "  type: rw",
        "  instances: 2",
        "    poolMode: transaction",
        "      max_prepared_statements: \"200\"",
        "        - name: pgbouncer",
        "  cluster:",
        &format!("    name: {DB}"),
    ] {
        ensure!(has(pooler, line), "the Pooler lacks the line '{line}'");
    }
    for (key, variable) in [
        ("url", "ORCH_DB_POOLED_URL"),
        ("directUrl", "ORCH_DB_DIRECT_URL"),
    ] {
        ensure!(
            has(configmap, &format!("      {key}: {{ env: {variable} }}")),
            "the ConfigMap's database.{key} is not {{ env: {variable} }}"
        );
    }
    ensure!(
        !configmap.contains("/run/secrets/db") && !deployment.contains("/run/secrets/db"),
        "the render still mounts or names the app Secret's uri file"
    );
    for (variable, whose, host) in [
        ("ORCH_DB_POOLED_URL", "the pooler's Service", POOLER),
        (
            "ORCH_DB_DIRECT_URL",
            "the cluster's -rw Service",
            &format!("{DB}-rw"),
        ),
    ] {
        let url = format!(
            "value: \"postgresql://$(ORCH_DB_USER):$(ORCH_DB_PASSWORD)@{host}.{ns}.svc:5432/$(ORCH_DB_NAME)\""
        );
        ensure!(
            deployment.contains(&url),
            "the Deployment's {variable} is not built on {whose} ({host}.{ns}.svc)"
        );
    }
    for key in ["username", "password", "dbname"] {
        ensure!(
            has(deployment, &format!("                  key: {key}")),
            "the Deployment does not read the app Secret's key {key}"
        );
    }
    ensure!(
        has(deployment, &format!("                  name: {DB}-app")),
        "the Deployment does not read the app Secret {DB}-app"
    );
    ensure!(
        has(deployment, "kind: Deployment"),
        "no orchestrator Deployment"
    );
    ensure!(
        has(deployment, &format!("  name: {ORCHESTRATOR}")),
        "the Deployment is not named {ORCHESTRATOR}"
    );
    ensure!(
        has(deployment, "            - name: CODER_A2A_TOKEN"),
        "the Deployment does not read the agent's bearer CODER_A2A_TOKEN"
    );
    Ok(())
}

pub fn render_only() -> Result<()> {
    need(&["helm"])?;
    let o = Objects::render(&namespace(&SCENARIO)?)?;
    for text in [
        o.cluster,
        o.pooler,
        o.configmap,
        o.deployment,
        o.service,
        o.pvc,
        o.service_account,
    ] {
        print!("{text}");
    }
    eprintln!(
        "ok   the render is the Cluster (3 instances, resources), the Pooler (transaction, max_prepared_statements 200) and the orchestrator's five objects, wired to the pooler and the -rw Service"
    );
    Ok(())
}

fn diagnostics(lab: &Lab) {
    let ours = |args: &[&str], keep| lab.asks("", args, keep);
    let logs = |object: &str, tail: &str| ours(&["logs", object, tail], 0);
    let labelled = |label: &str, tail: &str| {
        let args = ["logs", "-l", label, "--all-containers", "--prefix", tail];
        ours(&args, 0)
    };
    let all = format!("{CLUSTERS},{POOLERS},pods,deployments,services,pvc");
    let deployment = format!("deployment/{ORCHESTRATOR}");
    lab.group(
        "what the cluster says",
        vec![
            ours(&["get", &all, "-o", "wide"], 0),
            ours(&["get", &format!("{CLUSTERS}/{DB}"), "-o", "yaml"], 110),
            ours(&["get", &format!("{POOLERS}/{POOLER}"), "-o", "yaml"], 60),
            ours(&["get", "events", "--sort-by=.lastTimestamp"], 60),
        ],
    );
    lab.group(
        "the orchestrator (a Deployment that exits 78 says which key it refuses)",
        vec![
            logs(&deployment, "--tail=80"),
            ours(&["logs", &deployment, "--previous", "--tail=40"], 0),
        ],
    );
    if lab
        .k(&["logs", &deployment, "--previous"], "no earlier log")
        .is_ok_and(|log| log.contains("directUrl"))
    {
        println!(
            "NOTE: the orchestrator's log names directUrl: orchestrator.image.tag in deploy/chart/values.yaml is probably before the commit that introduced database.directUrl"
        );
    }
    lab.group(
        "the database pods and the pooler's pods",
        vec![
            labelled(&format!("cnpg.io/cluster={DB}"), "--tail=40"),
            labelled(POOLER_PODS, "--tail=60"),
        ],
    );
    lab.group(
        "the stand-ins",
        vec![
            logs("deployment/oidc", "--tail=30"),
            logs("deployment/mock-agent", "--tail=30"),
        ],
    );
    let operator = ["logs", "deployment/cnpg-cloudnative-pg", "--tail=120"];
    lab.group(
        "the operator",
        vec![
            lab.asks(OPERATORS, &["get", "pods", "-o", "wide"], 0),
            lab.asks(OPERATORS, &operator, 0),
        ],
    );
}

/// The pinned images of the stand-ins.
struct Images {
    node: String,
    wiremock: String,
    curl: String,
}

impl Images {
    fn pinned() -> Result<Self> {
        let read = |file: &str| {
            fs::read_to_string(root().join(file)).with_context(|| format!("read {file}"))
        };
        let wiremock = pin(SCENARIO.name, "wiremock_image")?;
        ensure!(
            runs(&read("compose.yaml")?, &wiremock),
            "UPSTREAM's wiremock_image ({wiremock}) is not the tag and digest compose.yaml's x-wiremock runs: move them together"
        );
        let dockerfile = read("dev/mock-oidc/Dockerfile")?;
        let node = node_image(&dockerfile).context(
            "dev/mock-oidc/Dockerfile has no FROM line with a node image by tag and digest",
        )?;
        Ok(Self {
            node: node.to_string(),
            wiremock,
            curl: pin("ratelimit-e2e", "curl_image")?,
        })
    }
}

/// Whether a line of the compose file is `image: <image>`, with or without a comment after it.
fn runs(compose: &str, image: &str) -> bool {
    compose.lines().any(|line| {
        line.trim_start()
            .strip_prefix("image: ")
            .and_then(|rest| rest.strip_prefix(image))
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    })
}

fn node_image(dockerfile: &str) -> Option<&str> {
    dockerfile
        .lines()
        .filter_map(|line| line.strip_prefix("FROM ")?.split(' ').next())
        .find(|image| image.starts_with("node:") && image.contains("@sha256:"))
}

/// The orchestrator image of the Deployment, and the commit its tag names.
fn orchestrator_image(deployment: &str) -> Option<(&str, &str)> {
    deployment.lines().find_map(|line| {
        let image = line
            .trim_start()
            .strip_prefix("image: \"")?
            .strip_suffix('"')?;
        let (_, commit) = image.split_once("orchestrator:sha-")?;
        commit
            .chars()
            .all(|c| c.is_ascii_hexdigit())
            .then_some((image, commit))
    })
}

/// The same question deploy.yml asks of other keys: is the tag's commit at or after the commit that
/// introduced the key? The key is in docs/api/config.schema.json.
fn knows_direct_url(commit: &str) -> Result<()> {
    const SCHEMA: &str = "docs/api/config.schema.json";
    let git = |args: &[&str]| Proc::new("git").arg("-C").arg(root()).args(args).probe();
    let (_, log) = git(&["log", "--format=%H", "-S", "directUrl", "--", SCHEMA])?;
    let Some(intro) = log.lines().last() else {
        note(format!(
            "no history here (or no commit introduces directUrl in {SCHEMA}): the check is skipped, a Deployment that exits 78 would say it in the diagnostics"
        ));
        return Ok(());
    };
    let object = format!("{commit}^{{commit}}");
    if git(&["rev-parse", "--verify", "--quiet", &object])?.0 != 0 {
        note(format!(
            "the commit {commit} named by orchestrator.image.tag is not in this checkout (a shallow clone?): the check is skipped"
        ));
        return Ok(());
    }
    let short = head(intro, 7);
    ensure!(
        git(&["merge-base", "--is-ancestor", intro, commit])?.0 == 0,
        "orchestrator.image.tag (sha-{commit}) is BEFORE {short}, the commit that introduced database.directUrl: that image refuses the key (exit 78). The bump job of orchestrator.yml moves the tag after the next build of main; run this again then"
    );
    ok(format!(
        "orchestrator.image.tag (sha-{commit}) is at or after {short}, which introduced database.directUrl"
    ));
    Ok(())
}

/// Empty as `name`.
fn or<'a>(value: &'a str, name: &'a str) -> &'a str {
    if value.is_empty() { name } else { value }
}

fn run(lab: &Lab) -> Result<()> {
    let images = Images::pinned()?;
    let objects = Objects::render(&lab.ns)?;
    let (image, commit) = orchestrator_image(&objects.deployment)
        .context("the Deployment has no orchestrator image by a sha-<commit> tag")?;
    ok(format!(
        "the chart's render is the Cluster (3 instances), the Pooler and the orchestrator's five objects; the orchestrator image is {image}"
    ));

    step("0. does the orchestrator image the chart pins know database.directUrl?");
    knows_direct_url(commit)?;

    step("1. namespaces, a storage class, the CloudNativePG operator");
    lab.make_namespaces()?;
    // The chart's default storage class is `longhorn` (database.storage.storageClass,
    // orchestrator.artifacts.storageClass).
    let class = quoted(&objects.cluster, "storageClass");
    ensure!(!class.is_empty(), "the render has no storage class");
    lab.storage_class(class)?;
    let operator = lab.download(PINS, "cnpg_chart", "cloudnative-pg.tgz")?;
    install_operator(lab, &operator)?;
    established(
        lab,
        &[CLUSTERS, POOLERS],
        "the CRDs Cluster and Pooler are not established",
    )?;
    ok("the CRDs Cluster and Pooler are established");

    step("2. the chart's database objects: a Cluster of three instances and a Pooler");
    lab.apply(&[
        &lab.write("cnpg-clusters.yaml", &objects.cluster)?,
        &lab.write("cnpg-pooler.yaml", &objects.pooler)?,
    ])?;
    ok(format!(
        "the Cluster {DB} and the Pooler {POOLER} are applied (the operator's webhooks and the CRDs' schemas accepted them)"
    ));
    let db = database(lab)?;
    pooler(lab)?;

    step(
        "3. the stand-ins: a mock issuer, a mock agent, a pod with curl, and the orchestrator's Secret",
    );
    let token = stand_ins(lab, &images)?;

    step(
        "4. the orchestrator, started with the chart's configuration, and a sampler of the database's sessions while it boots",
    );
    let boot = orchestrator(lab, &db, &objects, image)?;

    step("5. a request through the stack: a thread written and read");
    let before = request(lab, &db, token)?;

    step("6. who connected: the database's sessions, the sampled boot, and the pooler's counters");
    who_connected(lab, &db, &boot)?;
    counters(lab, before)?;

    step(
        "7. the run's password and secrets are in no ConfigMap, no Deployment, no pod, no event and no log",
    );
    secrets(lab)?;
    println!(
        "\nPOOLER E2E OK: three instances and a transaction-mode pooler ran, the orchestrator migrated and listened on the database itself and carried its requests through PgBouncer"
    );
    Ok(())
}

/// The pods of the database.
struct Database {
    primary: String,
    replicas: Vec<String>,
}

fn database(lab: &Lab) -> Result<Database> {
    let object = format!("{CLUSTERS}/{DB}");
    until(
        seconds("CLUSTER_TIMEOUT_SECS", 720)?,
        EVERY,
        &format!("the cluster {DB} to be Ready with 3 instances"),
        || {
            let ready = lab.condition(&object, "Ready");
            let instances = lab.field(&object, ".status.instances");
            let up = lab.field(&object, ".status.readyInstances");
            let pod = primary(lab, DB);
            Ok((
                ready == "True" && instances == "3" && up == "3" && !pod.is_empty(),
                format!(
                    "Ready={} instances={} readyInstances={} primary={}",
                    or(&ready, "unset"),
                    or(&instances, "0"),
                    or(&up, "0"),
                    or(&pod, "none")
                ),
            ))
        },
    )?;
    let primary = primary(lab, DB);
    ok(format!(
        "the cluster {DB} is Ready with 3 instances ({}, primary {primary})",
        lab.field(&object, ".status.image")
    ));
    until(120, EVERY, "the primary to stream to two replicas", || {
        let n = rows(
            lab,
            &primary,
            "SELECT count(*) FROM pg_stat_replication WHERE state = 'streaming'",
        )?;
        Ok((n == "2", format!("streaming replicas: {n}")))
    })?;
    let pods = lab.json(&["pods", "-l", DB_PODS])?;
    let others = jq(
        &[
            "--arg",
            "p",
            &primary,
            ".items[] | select(.metadata.name != $p) | .metadata.name",
        ],
        &pods,
    )?;
    let replicas: Vec<String> = others.lines().map(str::to_string).collect();
    ensure!(
        replicas.len() == 2,
        "the cluster does not have two pods besides the primary: {}",
        replicas.join(" ")
    );
    ok(format!(
        "the primary {primary} streams to two replicas ({})",
        replicas.join(" ")
    ));
    const RESOURCES: &str =
        r#"[.items[] | .spec.containers[] | select(.name == "postgres") | .resources]"#;
    let asked = format!(
        r#"{RESOURCES} | length == 3 and all(.requests.cpu == "500m" and .requests.memory == "1Gi" and .limits.memory == "2Gi")"#
    );
    ensure!(
        holds(&asked, &pods)?,
        "the three PostgreSQL pods do not all have the resources the values ask for (requests 500m and 1Gi, memory limit 2Gi): {}",
        jq(&["-c", RESOURCES], &pods)?
    );
    ok(
        "each of the three PostgreSQL pods has the resources of the values: requests 500m CPU and 1Gi, a memory limit of 2Gi",
    );
    Ok(Database { primary, replicas })
}

/// Whether a version is 1.21 or later, `None` when it is not a version.
fn has_prepared_statements(version: &str) -> Option<bool> {
    let mut parts = version.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts
        .next()?
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()?;
    Some((major, minor) >= (1, 21))
}

fn pooler(lab: &Lab) -> Result<()> {
    let deployment = format!("deployment/{POOLER}");
    let mut image = String::new();
    until(
        seconds("POOLER_TIMEOUT_SECS", 300)?,
        EVERY,
        &format!("the Pooler's Deployment {POOLER} to have 2 available pods"),
        || {
            let available = lab.field(&deployment, ".status.availableReplicas");
            image = lab.field(&format!("{POOLERS}/{POOLER}"), ".status.image");
            Ok((
                available == "2" && !image.is_empty(),
                format!(
                    "availableReplicas={} image={}",
                    or(&available, "0"),
                    or(&image, "none")
                ),
            ))
        },
    )?;
    ok(format!("the Pooler {POOLER} runs two pods of {image}"));
    let version = image.rsplit(':').next().unwrap_or_default();
    match has_prepared_statements(version) {
        Some(true) => ok(format!(
            "PgBouncer {version} is 1.21 or later, which max_prepared_statements needs"
        )),
        Some(false) => {
            bail!("PgBouncer {version} is older than 1.21, which max_prepared_statements needs")
        }
        None => bail!(
            "the pooler's image tag '{version}' is not a version: the scenario cannot say it is 1.21 or later ({image})"
        ),
    }
    ensure!(
        holds(
            ".spec.ports | any(.port == 5432)",
            &lab.json(&["service", POOLER])?
        )?,
        "the Service {POOLER} does not serve 5432"
    );
    let json = lab.json(&["deployment", POOLER])?;
    ensure!(
        holds(
            r#"[.spec.template.spec.containers[] | select(.name == "pgbouncer") | .resources] | length == 1 and all(.requests.cpu == "100m" and .requests.memory == "128Mi" and .limits.memory == "256Mi")"#,
            &json
        )?,
        "the pooler's pgbouncer container does not have the resources the values ask for: {}",
        jq(
            &[
                "-c",
                "[.spec.template.spec.containers[] | .name, .resources]"
            ],
            &json
        )?
    );
    ok(format!(
        "the Service {POOLER} serves 5432 and the pgbouncer container has the resources of the values (requests 100m and 128Mi, a memory limit of 256Mi)"
    ));
    // The pod's instance manager writes PgBouncer's configuration to /controller/configs/pgbouncer.ini
    // (pkg/management/pgbouncer/config at v1.30.1: ConfigsDir is the scratch directory /controller plus
    // /configs; the password of the auth user is in userlist.txt, which is not read here). The path is
    // read from the source, not run: when the file cannot be read, the pool mode and the parsed statements
    // are asserted from the pooler's metrics in step 6 instead.
    let pods = lab.json(&["pods", "-l", POOLER_PODS])?;
    let pod = jq(&[".items[0].metadata.name // empty"], &pods)?;
    ensure!(!pod.is_empty(), "the Pooler has no pod");
    let ini = lab
        .k(
            &[
                "exec",
                &pod,
                "-c",
                "pgbouncer",
                "--",
                "cat",
                "/controller/configs/pgbouncer.ini",
            ],
            "no pgbouncer.ini",
        )
        .unwrap_or_default();
    if ini.is_empty() {
        note(format!(
            "PgBouncer's pgbouncer.ini could not be read at /controller/configs in the pod {pod}: the pool mode and the parsed statements are asserted from the pooler's metrics below"
        ));
        return Ok(());
    }
    check_ini(&ini)?;
    ok(format!(
        "PgBouncer's pgbouncer.ini (in the pod {pod}) says pool_mode = transaction, max_prepared_statements = 200, max_client_conn = 1000, default_pool_size = 20"
    ));
    Ok(())
}

fn check_ini(ini: &str) -> Result<()> {
    for (key, want) in [
        ("pool_mode", "transaction"),
        ("max_prepared_statements", "200"),
        ("max_client_conn", "1000"),
        ("default_pool_size", "20"),
    ] {
        let values: Vec<&str> = ini
            .lines()
            .filter_map(|line| line.split_once('='))
            .filter(|(k, _)| k.trim_end_matches(' ') == key)
            .map(|(_, v)| v.trim_start_matches(' '))
            .collect();
        ensure!(
            values.contains(&want),
            "PgBouncer's {key} is not {want}, the chart's value: '{}'",
            values.join(" ")
        );
    }
    Ok(())
}

/// curl in the pod of the stand-ins.
fn curl(lab: &Lab, args: &[&str]) -> Result<String> {
    let cmd = lab
        .kubectl()
        .args(["exec", "curl-client", "--", "curl", "-sS"])
        .args(["--max-time", "40"])
        .args(args);
    must(cmd, "curl in the cluster failed")
}

/// Starts the stand-ins, and gives the access token of dev@example.com.
fn stand_ins(lab: &Lab, images: &Images) -> Result<String> {
    let oidc_secret = random_hex(16)?;
    let secret = |file: &str, value: &str| -> Result<String> {
        lab.secret(value)?;
        Ok(lab.write(file, value)?.display().to_string())
    };
    let client = secret("oidc-secret", &oidc_secret)?;
    let tools = secret("thread-tools-secret", &random_hex(32)?)?;
    let agent = secret("agent-token", &random_hex(16)?)?;
    let create = |args: &[&str]| lab.k(&[&["create"], args].concat(), "kubectl create failed");
    let from = |file: String| format!("--from-file={file}");
    create(&[
        "secret",
        "generic",
        "oidc-client",
        &from(format!("CLIENT_SECRET={client}")),
    ])?;
    // What the chart's ExternalSecret would have made (ExternalSecrets are off in the values): the keys
    // the Deployment reads. The agent's bearer is the key CODER_A2A_TOKEN.
    create(&[
        "secret",
        "generic",
        ORCHESTRATOR,
        &from(format!("thread-tools-secret={tools}")),
        &from(format!("CODER_A2A_TOKEN={agent}")),
    ])?;
    lab.label(&["secret", "oidc-client", ORCHESTRATOR])?;
    let dev = |path: &str| root().join("dev").join(path).display().to_string();
    create(&[
        "configmap",
        "oidc-app",
        &from(format!("server.mjs={}", dev("mock-oidc/server.mjs"))),
        &from(format!("users.json={}", dev("mock-oidc/users.json"))),
    ])?;
    for (name, dir) in [
        ("mock-agent-mappings", "wiremock/agent/mappings"),
        ("mock-agent-files", "wiremock/agent/__files"),
    ] {
        create(&["configmap", name, &from(dev(dir))])?;
    }
    let objects = fs::read_to_string(chart().join("tests/pooler-e2e/stand-ins.yaml"))
        .context("read stand-ins.yaml")?
        .replace("__NODE_IMAGE__", &images.node)
        .replace("__WIREMOCK_IMAGE__", &images.wiremock)
        .replace("__CURL_IMAGE__", &images.curl);
    lab.apply(&[&lab.write("stand-ins.yaml", &objects)?])?;
    lab.rollout("", "oidc", 240, "the mock issuer did not become ready")?;
    lab.rollout("", "mock-agent", 240, "the mock agent did not become ready")?;
    lab.k(
        &[
            "wait",
            "--for=condition=Ready",
            "pod/curl-client",
            "--timeout=240s",
        ],
        "the curl pod did not become ready",
    )?;
    ok(format!(
        "the mock issuer ({}), the mock agent ({}) and a curl pod run",
        images.node, images.wiremock
    ));
    let card = curl(lab, &["http://mock-agent:8080/.well-known/agent-card.json"])
        .context("the mock agent's card does not answer")?;
    ensure!(
        holds(
            r#".supportedInterfaces[0].url | test("^http://mock-agent:8080/")"#,
            &card
        )?,
        "the mock agent's card does not name http://mock-agent:8080 as its interface: {}",
        head(&card, 300)
    );
    ok(
        "the mock agent's card names http://mock-agent:8080/a2a (the Host header the orchestrator uses)",
    );
    let answer = curl(
        lab,
        &[
            "-u",
            &format!("another-agentic:{oidc_secret}"),
            "--data-urlencode",
            "grant_type=client_credentials",
            "--data-urlencode",
            "user=dev@example.com",
            "http://oidc:8080/token",
        ],
    )?;
    let token = jq(&[".access_token // empty"], &answer)?;
    ensure!(
        !token.is_empty(),
        "the mock issuer gave no token for dev@example.com"
    );
    lab.secret(&token)?;
    let claims = jq(
        &[
            "-R",
            r#"split(".") | .[1] | gsub("-"; "+") | gsub("_"; "/") | @base64d | fromjson"#,
        ],
        &token,
    )
    .context("the token is not a JWT")?;
    ensure!(
        holds(
            r#".iss == "http://oidc:8080" and .aud == "another-agentic" and (.agentic_roles | index("user")) and .email == "dev@example.com""#,
            &claims
        )?,
        "the token's claims are not the chart's (aud another-agentic, the role in agentic_roles, the e-mail): {}",
        jq(&["-c", "{iss, aud, agentic_roles, email}"], &claims)?
    );
    ok(
        "the mock issuer gives dev@example.com a token for the audience another-agentic with the role user in agentic_roles",
    );
    Ok(token)
}

/// The chart's ConfigMap with two lines changed: the environment and the issuer. A production
/// orchestrator takes only an https issuer, and a kind cluster has no certificate authority for one.
fn run_configmap(chart: &str) -> Result<String> {
    let mut changed = Vec::new();
    let mut text = String::new();
    for line in chart.lines() {
        let new = match line {
            "      environment: production" => "      environment: development",
            r#"        issuer: "https://auth.pooler-e2e.example.org/realms/e2e""# => {
                r#"        issuer: "http://oidc:8080""#
            }
            other => other,
        };
        if new != line {
            changed.push(new.trim());
        }
        text.push_str(new);
        text.push('\n');
    }
    ensure!(
        changed == ["environment: development", r#"issuer: "http://oidc:8080""#],
        "the run's ConfigMap does not differ from the chart's in exactly the environment and the issuer, but in: {}",
        changed.join(", ")
    );
    Ok(text)
}

/// What the boot of the orchestrator showed.
struct Boot {
    orchestrator: String,
    poolers: Vec<String>,
    /// The sampled sessions, as [`Session`] reads them.
    sampled: String,
}

fn orchestrator(lab: &Lab, db: &Database, objects: &Objects, image: &str) -> Result<Boot> {
    let configmap = lab.write(
        "orchestrator-configmap.yaml",
        &run_configmap(&objects.configmap)?,
    )?;
    ok(
        "the run's ConfigMap differs from the chart's in exactly two lines: server.environment (development) and auth.jwt.issuer (http://oidc:8080)",
    );
    // The sampler: one psql on the primary that asks every 20 ms for the sessions of the database
    // `orchestrator` that have a client address (the instance manager uses the socket, so every such
    // session is a client's), with the first characters of what each last ran. The migrations of an empty
    // database take a fraction of a second: they are caught only if a sample falls in them.
    let sql = lab.write(
        "sampler.sql",
        "SELECT host(client_addr), state, replace(left(query, 80), chr(10), ' ') FROM pg_stat_activity WHERE datname = current_database() AND client_addr IS NOT NULL AND pid <> pg_backend_pid()\n\\watch 0.02\n",
    )?;
    let sampler = lab.beside(
        &session(lab, &db.primary),
        Stdio::from(fs::File::open(sql)?),
        "sampler.out",
        None,
    )?;
    sleep(Duration::from_secs(2));
    lab.apply(&[
        &configmap,
        &lab.write("orchestrator-serviceaccount.yaml", &objects.service_account)?,
        &lab.write("orchestrator-pvc.yaml", &objects.pvc)?,
        &lab.write("orchestrator-service.yaml", &objects.service)?,
        &lab.write("orchestrator-deployment.yaml", &objects.deployment)?,
    ])?;
    ok(format!(
        "the orchestrator's ConfigMap, ServiceAccount, claim, Service and Deployment are applied (image {image})"
    ));
    let limit = seconds("ORCHESTRATOR_TIMEOUT_SECS", 420)?;
    lab.rollout(
        "",
        ORCHESTRATOR,
        limit,
        &format!(
            "the orchestrator did not become ready within {limit}s (its readiness probe is /readyz: 503 until the database answers and the issuer's keys are fetched)"
        ),
    )?;
    sleep(Duration::from_secs(3));
    drop(sampler);
    ok(format!(
        "the Deployment {ORCHESTRATOR} is ready: its /readyz answered 200 to the kubelet"
    ));
    for path in ["/healthz", "/readyz"] {
        let url = format!("http://{ORCHESTRATOR}:8080{path}");
        let status = curl(lab, &["-o", "/dev/null", "-w", "%{http_code}", &url])?;
        ensure!(status == "200", "{path} is not 200 but {status}");
    }
    ok("/healthz and /readyz answer 200 from another pod");
    let log = lab.k(
        &["logs", &format!("deployment/{ORCHESTRATOR}")],
        "no log of the orchestrator",
    )?;
    ensure!(
        log.contains("database.directUrl is set"),
        "the orchestrator did not log 'database.directUrl is set': it did not take the key (its log: {})",
        head(&log, 600)
    );
    ensure!(
        log.contains("database migrations applied"),
        "the orchestrator did not log 'database migrations applied'"
    );
    ok(
        "the orchestrator logged that database.directUrl is set (the migrations and the LISTEN connection use it) and that its migrations were applied",
    );
    let label = "app.kubernetes.io/component=orchestrator";
    let orchestrator = jq(
        &[".items[0].status.podIP // empty"],
        &lab.json(&["pods", "-l", label])?,
    )?;
    ensure!(
        !orchestrator.is_empty(),
        "the orchestrator's pod has no address"
    );
    let addresses = jq(
        &[".items[].status.podIP // empty"],
        &lab.json(&["pods", "-l", POOLER_PODS])?,
    )?;
    let poolers: Vec<String> = addresses.lines().map(str::to_string).collect();
    ensure!(
        poolers.len() == 2,
        "the pooler does not have two pod addresses: '{addresses}'"
    );
    note(format!(
        "addresses: orchestrator {orchestrator}, pooler {}",
        poolers.join(" ")
    ));
    let sampled = fs::read(lab.file("sampler.out"))?;
    Ok(Boot {
        orchestrator,
        poolers,
        sampled: String::from_utf8_lossy(&sampled).into_owned(),
    })
}

/// A UUID of version 4 from openssl.
fn uuid() -> Result<String> {
    let hex = random_hex(16)?;
    ensure!(hex.len() == 32, "openssl gave no 16 bytes");
    Ok(format!(
        "{}-{}-4{}-a{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..]
    ))
}

/// The chat API is the procedures of ADR 0125, in CBOR: the calls are made by the client of
/// orchestrator/crates/pooler-e2e, which asserts what each answers and exits non-zero with the reason when
/// one does not hold. It reaches the orchestrator through a port-forward of its Service, so it is a client
/// from outside the cluster, as a person's is. Gives the pooler's transactions before the request.
fn request(lab: &Lab, db: &Database, token: String) -> Result<u64> {
    let built = root().join("orchestrator/target/release/pooler-e2e-client");
    let client = PathBuf::from(var("POOLER_E2E_CLIENT", &built.display().to_string()));
    ensure!(
        is_executable(&client),
        "the client {} is not built: cargo build --release --locked -p orch-pooler-e2e (in orchestrator/), or set POOLER_E2E_CLIENT",
        client.display()
    );
    let port = var("POOLER_E2E_FORWARD_PORT", "18080");
    let url = format!("http://127.0.0.1:{port}");
    let forward = lab.beside(
        &lab.kubectl()
            .args(["port-forward", "--address", "127.0.0.1"])
            .args([&format!("service/{ORCHESTRATOR}"), &format!("{port}:8080")]),
        Stdio::null(),
        "port-forward.out",
        Some("port-forward.log"),
    )?;
    until(
        60,
        EVERY,
        &format!("the port-forward to the Service {ORCHESTRATOR} to answer /healthz"),
        || {
            let get = Proc::new("curl")
                .args(["-sS", "-o", "/dev/null", "--max-time", "5", "--fail"])
                .arg(format!("{url}/healthz"));
            Ok((true, must(get, "no answer")?))
        },
    )?;
    ok(format!(
        "the Service {ORCHESTRATOR} is reached from the runner at 127.0.0.1:{port} (kubectl port-forward)"
    ));
    let rpc = |args: &[&str], why: &str| {
        let call = Proc::new(&client)
            .env("POOLER_E2E_URL", &url)
            .env("POOLER_E2E_TOKEN", &token)
            .args(args);
        must(call, why)
    };
    rpc(
        &["me"],
        "getMe is not dev@example.com with the role user (the token is the issuer's and the orchestrator must verify it)",
    )?;
    ok(
        "getMe: dev@example.com, role user (the token is the issuer's and the orchestrator verified it)",
    );
    let (thread, run, message) = (uuid()?, uuid()?, uuid()?);
    let before = pool_metric(lab, TRANSACTIONS)?;
    note(format!(
        "transactions the pooler has carried for the database orchestrator so far: {before}"
    ));
    // The mock agent completes at once; the client waits for RUN_FINISHED and gives up after 60 seconds.
    rpc(
        &["run", "mock-coder", &thread, &run, &message, TEXT],
        "the run did not finish (no RUN_FINISHED in its stream)",
    )?;
    ok(format!(
        "runAgent mock-coder started thread {thread} and its run finished (RUN_FINISHED in its CBOR stream)"
    ));
    until(
        90,
        EVERY,
        &format!("the thread {thread} to end done"),
        || {
            let state = rpc(&["state", &thread], "getThread failed")?;
            Ok((state == "done", format!("state={}", or(&state, "unknown"))))
        },
    )?;
    ok(
        "the thread ends done (the dispatcher claimed its job through the pooler and the mock agent completed it)",
    );
    rpc(
        &["rename", &thread, TITLE],
        &format!("patchThread {thread} did not return the new title"),
    )?;
    ensure!(
        rpc(&["title", &thread], "getThread failed")? == TITLE,
        "getThread {thread} does not say the new title"
    );
    rpc(
        &["list", &thread, TITLE],
        "listThreads does not list the thread with its new title",
    )?;
    ok(format!(
        "patchThread renamed the thread (a write), getThread {thread} and listThreads read the new title back"
    ));
    rpc(
        &["export", &thread, TEXT],
        "the thread's export does not hold the person's message",
    )?;
    ok("the thread's export holds the person's message");
    drop(forward);
    let holds_row = |pod: &str| -> Result<bool> {
        let sql =
            format!("SELECT count(*) FROM threads WHERE id = '{thread}' AND title = '{TITLE}'");
        Ok(rows(lab, pod, &sql)? == "1")
    };
    ensure!(
        holds_row(&db.primary)?,
        "the primary does not hold the thread {thread} with its new title"
    );
    ok("the primary holds the thread row, with the new title");
    until(60, EVERY, "both replicas to hold the thread row", || {
        let mut n = 0;
        for pod in &db.replicas {
            n += usize::from(holds_row(pod)?);
        }
        Ok((n == 2, format!("replicas that hold the row: {n} of 2")))
    })?;
    ok("both replicas hold the thread row too (three instances, streamed)");
    Ok(before)
}

/// A client session of the database: a line `address|state|query`.
struct Session<'a> {
    address: &'a str,
    query: &'a str,
}

fn sessions(text: &str) -> impl Iterator<Item = Session<'_>> {
    text.lines().filter_map(|line| {
        let mut fields = line.splitn(3, '|');
        let address = fields.next()?;
        let query = fields.nth(1)?;
        Some(Session { address, query })
    })
}

impl Session<'_> {
    fn listens(&self) -> bool {
        self.query.starts_with("LISTEN ")
    }

    /// sqlx's lock, its table or DDL.
    fn migrates(&self) -> bool {
        [
            "_sqlx_migrations",
            "pg_advisory_lock",
            "pg_advisory_unlock",
            "CREATE TABLE",
            "CREATE INDEX",
            "ALTER TABLE",
        ]
        .iter()
        .any(|statement| self.query.contains(statement))
    }
}

fn who_connected(lab: &Lab, db: &Database, boot: &Boot) -> Result<()> {
    let now = rows(
        lab,
        &db.primary,
        "SELECT host(client_addr) || '|' || state || '|' || replace(left(query, 80), chr(10), ' ') FROM pg_stat_activity WHERE datname = 'orchestrator' AND client_addr IS NOT NULL AND backend_type = 'client backend' AND pid <> pg_backend_pid() ORDER BY 1",
    )
    .context("cannot read pg_stat_activity")?;
    let (direct, pooled) = check_sessions(&now, boot)?;
    ok(format!(
        "every session that comes from the orchestrator's address ({direct}) is the wakeup's LISTEN: direct, as database.directUrl says"
    ));
    ok(format!(
        "{pooled} sessions of the database come from the two pooler pods, none of them a LISTEN: the requests, the dispatcher and the rest go through PgBouncer"
    ));
    let others: Vec<&str> = now
        .lines()
        .filter(|line| {
            let address = line.split('|').next().unwrap_or_default();
            address != boot.orchestrator && !boot.poolers.iter().any(|ip| ip == address)
        })
        .collect();
    if !others.is_empty() {
        note(format!(
            "sessions from other addresses (information only): {}",
            others.join(";")
        ));
    }
    note(format!(
        "the sampler recorded {} session rows while the orchestrator started",
        boot.sampled.lines().count()
    ));
    match check_boot(boot)? {
        Some(statement) => ok(format!(
            "while the orchestrator started, a session from its OWN address ran the migrations ({}...); no pooler pod ever did",
            head(statement, 60)
        )),
        None => note(
            "the sampler caught no migration statement from any address (a migration is a second long); the orchestrator's log line and the listener above are the evidence, and no pooler pod ran one",
        ),
    }
    Ok(())
}

/// How many sessions come from the orchestrator itself, all of them the LISTEN, and how many from the
/// pooler, none of them a LISTEN.
fn check_sessions(now: &str, boot: &Boot) -> Result<(usize, usize)> {
    let all = now.lines().collect::<Vec<_>>().join(";");
    let direct: Vec<Session> = sessions(now)
        .filter(|s| s.address == boot.orchestrator)
        .collect();
    ensure!(
        !direct.is_empty(),
        "no session of the database comes from the orchestrator's own address {}: the wakeup's LISTEN connection should (sessions: {all})",
        boot.orchestrator
    );
    if let Some(other) = direct.iter().find(|s| !s.listens()) {
        bail!(
            "a session from the orchestrator's own address, which reaches the database itself, is not the LISTEN connection: {}",
            other.query
        );
    }
    let pooled: Vec<Session> = sessions(now)
        .filter(|s| boot.poolers.iter().any(|ip| ip == s.address))
        .collect();
    if let Some(listener) = pooled.iter().find(|s| s.listens()) {
        bail!(
            "a LISTEN session comes from the pooler {}: a transaction pooler cannot keep it",
            listener.address
        );
    }
    ensure!(
        !pooled.is_empty(),
        "no session of the database comes from a pooler pod: the requests do not go through the pooler (sessions: {all})"
    );
    Ok((direct.len(), pooled.len()))
}

/// The first migration statement the orchestrator's own address was seen to run, if one was; a pooler pod
/// that ran one is an error.
fn check_boot(boot: &Boot) -> Result<Option<&str>> {
    let migrations = || sessions(&boot.sampled).filter(Session::migrates);
    if let Some(s) = migrations().find(|s| boot.poolers.iter().any(|ip| ip == s.address)) {
        bail!(
            "the pooler pod {} ran a migration statement (sqlx's lock, _sqlx_migrations or DDL): the migrations went through the pooler, not the database itself",
            s.address
        );
    }
    Ok(migrations()
        .find(|s| s.address == boot.orchestrator && !s.listens())
        .map(|s| s.query))
}

/// The values of a metric of the database `orchestrator` in a pod's metrics.
fn metric_values(metrics: &str, name: &str) -> Vec<f64> {
    metrics
        .lines()
        .filter(|line| {
            line.strip_prefix(name)
                .is_some_and(|rest| rest.starts_with('{'))
                && line.contains(r#"database="orchestrator""#)
        })
        .filter_map(|line| line.rsplit(' ').next()?.parse().ok())
        .collect()
}

/// [`metric_values`] over the pooler's pods (none of a pod that does not answer).
fn pool_values(lab: &Lab, name: &str) -> Result<Vec<f64>> {
    let pods = lab.k(
        &["get", "pods", "-l", POOLER_PODS, "-o", "name"],
        "cannot list the pooler's pods",
    )?;
    let mut values = Vec::new();
    for pod in pods.lines().filter_map(|line| line.strip_prefix("pod/")) {
        let path = format!(
            "/api/v1/namespaces/{}/pods/{pod}:9127/proxy/metrics",
            lab.ns
        );
        let (_, metrics) = lab.kube.probe(&["get", "--raw", &path])?;
        values.extend(metric_values(&metrics, name));
    }
    Ok(values)
}

fn pool_metric(lab: &Lab, name: &str) -> Result<u64> {
    Ok(pool_values(lab, name)?.iter().sum::<f64>() as u64)
}

/// PgBouncer counts in a period of its own (stats_period, 60 s by default) and the exporter reads what it
/// has: the counters are polled until they have moved, and the orchestrator's background work (the
/// dispatcher, the inbox) keeps moving them.
fn counters(lab: &Lab, before: u64) -> Result<()> {
    let mut after = 0;
    until(
        150,
        EVERY,
        "the pooler's count of transactions for the database orchestrator to rise",
        || {
            after = pool_metric(lab, TRANSACTIONS)?;
            Ok((
                after > before,
                format!("transactions for the database orchestrator: before {before}, now {after}"),
            ))
        },
    )?;
    ok(format!(
        "the pooler carried the requests: its transactions for the database orchestrator rose from {before} to {after}"
    ));
    let mut parsed = 0;
    until(
        150,
        EVERY,
        &format!(
            "the pooler to count prepared statements parsed by the orchestrator's clients ({PARSED})"
        ),
        || {
            parsed = pool_metric(lab, PARSED)?;
            Ok((
                parsed > 0,
                format!(
                    "prepared statements parsed by clients of the database orchestrator: {parsed}"
                ),
            ))
        },
    )?;
    ok(format!(
        "the pooler counted {parsed} prepared statements parsed by the orchestrator's clients (max_prepared_statements at work)"
    ));
    let modes = pool_values(lab, "cnpg_pgbouncer_pools_pool_mode")?;
    let said: Vec<String> = modes.iter().map(f64::to_string).collect();
    let said = said.join(" ");
    ensure!(
        !modes.is_empty(),
        "the pooler reports no pool for the database orchestrator"
    );
    ensure!(
        modes.iter().all(|mode| *mode == 2.0),
        "a pool of the database orchestrator is not in transaction mode (cnpg_pgbouncer_pools_pool_mode: {said}; 1 session, 2 transaction, 3 statement)"
    );
    ok(format!(
        "the pooler's pool mode for the database orchestrator is transaction (cnpg_pgbouncer_pools_pool_mode: {said})"
    ));
    Ok(())
}

fn secrets(lab: &Lab) -> Result<()> {
    let app = format!("{DB}-app");
    let password = jq(
        &[".data.password // empty | @base64d"],
        &lab.json(&["secret", &app])?,
    )?;
    ensure!(!password.is_empty(), "the app Secret {app} has no password");
    ensure!(
        password.len() == 64,
        "the app Secret's password is not 64 characters long"
    );
    ensure!(
        password.chars().all(|c| c.is_ascii_alphanumeric()),
        "the app Secret's password is not 64 letters and digits: a URL built from it would need escaping (this is CNPG's alphabet, UPSTREAM)"
    );
    ok("the generated password is 64 letters and digits, which a URL carries as it is");
    lab.secret(&password)?;
    let objects = format!("configmaps,deployments,pods,events,services,{CLUSTERS},{POOLERS}");
    let lines = lab.no_credential_in(&[""], &objects)?;
    ok(format!(
        "the password and the run's secrets are in none of the ConfigMaps, Deployments, pods, events and logs ({lines} lines read)"
    ));
    ensure!(
        holds(
            r#"[.spec.template.spec.containers[].env[]? | select(.name | test("^ORCH_DB_(POOLED|DIRECT)_URL$")) | .value | contains("$(ORCH_DB_PASSWORD)")] | length == 2 and all"#,
            &lab.json(&["deployment", ORCHESTRATOR])?
        )?,
        "the Deployment's two URL variables do not both name $(ORCH_DB_PASSWORD)"
    );
    ok(
        "both URLs in the Deployment are references to the password variable, which comes from the app Secret",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boot(sampled: &str) -> Boot {
        Boot {
            orchestrator: "10.0.0.1".into(),
            poolers: vec!["10.0.0.2".into(), "10.0.0.3".into()],
            sampled: sampled.into(),
        }
    }

    #[test]
    fn the_orchestrator_listens_and_the_pooler_carries_the_rest() -> Result<()> {
        let check = |now: &str| check_sessions(now, &boot(""));
        let listen = "10.0.0.1|idle|LISTEN \"wake\"";
        assert_eq!(
            check(&format!(
                "{listen}\n10.0.0.2|idle|SELECT 1 | 2\n10.0.0.3|idle|"
            ))?,
            (1, 2)
        );
        for (now, why) in [
            ("10.0.0.2|idle|SELECT 1", "the orchestrator's own address"),
            (listen, "from a pooler pod"),
            ("10.0.0.1|idle|SELECT 1", "is not the LISTEN"),
            (
                &format!("{listen}\n10.0.0.3|idle|LISTEN x"),
                "from the pooler 10.0.0.3",
            ),
        ] {
            let said = check(now).unwrap_err().to_string();
            assert!(said.contains(why), "{why}: {said}");
        }
        Ok(())
    }

    #[test]
    fn a_migration_through_the_pooler_is_an_error() -> Result<()> {
        assert_eq!(check_boot(&boot("10.0.0.2|active|SELECT 1"))?, None);
        assert_eq!(
            check_boot(&boot("10.0.0.1|active|CREATE TABLE x (a int)"))?,
            Some("CREATE TABLE x (a int)")
        );
        assert!(check_boot(&boot("10.0.0.3|active|ALTER TABLE x")).is_err());
        Ok(())
    }

    #[test]
    fn a_metric_is_the_databases_own() {
        let metrics = r#"# HELP m x
m{database="orchestrator",user="a"} 1.5e+01
m{database="pgbouncer"} 7
m_more{database="orchestrator"} 9
m{database="orchestrator"} 2"#;
        assert_eq!(metric_values(metrics, "m"), [15.0, 2.0]);
    }

    #[test]
    fn prepared_statements_need_1_21() {
        assert_eq!(has_prepared_statements("1.21.0"), Some(true));
        assert_eq!(has_prepared_statements("1.25.1-debian"), Some(true));
        assert_eq!(has_prepared_statements("2.0"), Some(true));
        assert_eq!(has_prepared_statements("1.20.1"), Some(false));
        assert_eq!(has_prepared_statements("latest"), None);
    }

    #[test]
    fn the_configmap_changes_in_two_lines_or_not_at_all() -> Result<()> {
        let chart = "a\n      environment: production\n        issuer: \"https://auth.pooler-e2e.example.org/realms/e2e\"\n";
        assert_eq!(
            run_configmap(chart)?,
            "a\n      environment: development\n        issuer: \"http://oidc:8080\"\n"
        );
        assert!(run_configmap("a\n      environment: production\n").is_err());
        assert!(run_configmap(&format!("{chart}      environment: production\n")).is_err());
        Ok(())
    }

    #[test]
    fn the_images_are_read_by_their_whole_name() {
        let compose = "x:\n  image: wiremock/wiremock:3@sha256:ab # why\n";
        assert!(runs(compose, "wiremock/wiremock:3@sha256:ab"));
        assert!(!runs(compose, "wiremock/wiremock:3@sha256:a"));
        assert_eq!(
            node_image("# x\nFROM node:24@sha256:ab AS b\n"),
            Some("node:24@sha256:ab")
        );
        assert_eq!(node_image("FROM node:24\n"), None);
        let deployment = "  image: \"ghcr.io/x/orchestrator:sha-0123abc\"\n";
        assert_eq!(
            orchestrator_image(deployment),
            Some(("ghcr.io/x/orchestrator:sha-0123abc", "0123abc"))
        );
    }

    #[test]
    fn the_ini_has_the_charts_values() {
        let ini = "[pgbouncer]\npool_mode = transaction\nmax_prepared_statements = 200\nmax_client_conn = 1000\ndefault_pool_size = 20\n";
        assert!(check_ini(ini).is_ok());
        assert!(check_ini(&ini.replace("transaction", "session")).is_err());
        assert!(check_ini(&ini.replace("= 20\n", "= 200\n")).is_err());
    }
}
