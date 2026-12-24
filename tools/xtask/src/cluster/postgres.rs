//! What `cluster backup-e2e` and `cluster pooler-e2e` share: the CloudNativePG operator, the chart's
//! database cluster and psql in its pods.

use std::path::Path;
use std::time::Duration;

use anyhow::{Result, ensure};

use super::Proc;
use super::throwaway::{Lab, must, must_feed, ok};

/// The scenario whose UPSTREAM file pins the operator's chart.
pub const PINS: &str = "backup-e2e";
/// The suffix of the operator's namespace.
pub const OPERATORS: &str = "-operators";
/// The chart's cluster, by name.
pub const DB: &str = "another-agentic-db";
pub const CLUSTERS: &str = "clusters.postgresql.cnpg.io";
pub const EVERY: Duration = Duration::from_secs(3);

/// Installs the operator from its downloaded chart.
pub fn install_operator(lab: &Lab, archive: &Path) -> Result<()> {
    lab.install("cnpg", archive, OPERATORS, &[])?;
    ok(format!(
        "the CloudNativePG operator {} runs in {}",
        lab.image_of(OPERATORS, "cnpg-cloudnative-pg")?,
        lab.space(OPERATORS)
    ));
    Ok(())
}

pub fn established(lab: &Lab, crds: &[&str], why: &str) -> Result<()> {
    let names = crds.iter().map(|crd| format!("crd/{crd}"));
    let wait = lab
        .kube
        .kubectl()
        .args(["wait", "--for=condition=Established"])
        .args(names)
        .arg("--timeout=60s");
    must(wait, why).map(drop)
}

/// The name of the pod that is the cluster's primary, empty when there is none.
pub fn primary(lab: &Lab, cluster: &str) -> String {
    lab.field(&format!("{CLUSTERS}/{cluster}"), ".status.currentPrimary")
}

fn psql(lab: &Lab, pod: &str, exec: &[&str], args: &[&str]) -> Proc {
    lab.kubectl()
        .arg("exec")
        .args(exec)
        .args([pod, "-c", "postgres", "--", "psql", "-X", "-q"])
        .args(args)
}

/// The rows of the last statement, asked in the pod as the superuser by the socket.
pub fn rows(lab: &Lab, pod: &str, sql: &str) -> Result<String> {
    let args = [
        "-At",
        "-v",
        "ON_ERROR_STOP=1",
        "-d",
        "orchestrator",
        "-c",
        sql,
    ];
    must(psql(lab, pod, &[], &args), "psql failed")
}

fn primary_of(lab: &Lab, cluster: &str) -> Result<String> {
    let pod = primary(lab, cluster);
    ensure!(!pod.is_empty(), "the cluster {cluster} has no primary pod");
    Ok(pod)
}

/// [`rows`] of the cluster's primary.
pub fn query(lab: &Lab, cluster: &str, sql: &str) -> Result<String> {
    rows(lab, &primary_of(lab, cluster)?, sql)
}

/// Runs SQL on the cluster's primary, as the owner of the database.
pub fn as_owner(lab: &Lab, cluster: &str, sql: &str) -> Result<()> {
    let args = ["-v", "ON_ERROR_STOP=1", "-d", "orchestrator", "-f", "-"];
    let cmd = psql(lab, &primary_of(lab, cluster)?, &["-i"], &args);
    let sql = format!("SET ROLE orchestrator;\n{sql}");
    must_feed(cmd, sql.as_bytes(), "psql failed").map(drop)
}

/// A psql that runs what it reads on its standard input, its columns separated by `|`.
pub fn session(lab: &Lab, pod: &str) -> Proc {
    let args = ["-At", "-F", "|", "-d", "orchestrator", "-f", "-"];
    psql(lab, pod, &["-i"], &args)
}
