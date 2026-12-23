//! `cluster platform-up` and `cluster platform-down`: the published Platform API and its operator in
//! a kind cluster, which the admin area's tests drive (`web/e2e-platform`, web/readme/platform-tests.md).
//! Safe to run again: every step is an upgrade or an apply.
//!
//! The charts are pulled by version and compared with the digests of `dev/platform/UPSTREAM`. With
//! `PLATFORM_CHARTS`, a folder that holds `aap-operator-crds` and `aap-operator` (the platform's
//! `deploy/operator-crds` and `deploy/operator`, copied or linked), those are installed instead: a
//! Platform API that is not released yet. Needs docker, kind, kubectl, helm and curl.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::kagent::has_cluster;
use super::{
    Keep, Kube, Proc, chart_file, die, digest_of, helm_pull, must, parse_pins, pin, poll,
    require_tools, show,
};
use crate::util::{TempDir, root};

const JOB: &str = "platform-up";
const CLUSTER: &str = "platform";
const NAMESPACE: &str = "platform";
const CHARTS: &str = "ghcr.io/vymalo/another-agentic-platform/charts";
const API: &str = "http://127.0.0.1:18105";
const UPSTREAM: &str = "dev/platform/UPSTREAM";
/// The images built here and loaded into the node: the tag and the folder.
const IMAGES: [(&str, &str); 2] = [
    ("another-agentic-system/mock-oidc:dev", "dev/mock-oidc"),
    (
        "docker.io/another-agentic-system/e2e-agent:dev",
        "dev/platform/agent",
    ),
];

/// Where a chart comes from: a folder of `PLATFORM_CHARTS`, or the registry.
fn local_chart(charts: Option<&str>, name: &str) -> Option<PathBuf> {
    charts
        .filter(|dir| !dir.is_empty())
        .map(|dir| Path::new(dir).join(name))
}

fn chart(tmp: &Path, name: &str, digest_key: &str) -> Result<PathBuf> {
    let charts = std::env::var("PLATFORM_CHARTS").ok();
    if let Some(dir) = local_chart(charts.as_deref(), name) {
        println!("ok   {name} is {} (not the pinned chart)", dir.display());
        return Ok(dir);
    }
    let pins = parse_pins(&std::fs::read_to_string(root().join(UPSTREAM))?);
    let version = pin(&pins, "platform_version", UPSTREAM)?;
    let want = pin(&pins, digest_key, UPSTREAM)?;
    let reference = format!("{CHARTS}/{name}");
    let (worked, out) = helm_pull(&format!("oci://{reference}"), version, tmp, false)?;
    if !worked {
        return Err(die(format!(
            "{JOB}: helm pull {reference} {version} failed: {out}"
        )));
    }
    let digest = digest_of(&out).unwrap_or_default();
    if digest != want {
        return Err(die(format!(
            "{JOB}: oci://{reference}:{version} has digest '{digest}', {UPSTREAM} pins {want} ({digest_key})"
        )));
    }
    println!("ok   oci://{reference}:{version} is {digest}");
    Ok(chart_file(tmp, &reference, version))
}

fn diagnose(kube: &Kube) {
    let ns = |args: &[&str]| kube.kubectl().args(["-n", NAMESPACE]).args(args);
    show("pods", ns(&["get", "pods", "-o", "wide"]), Keep::All);
    show(
        "events",
        ns(&["get", "events", "--sort-by=.lastTimestamp"]),
        Keep::Tail(30),
    );
    for deployment in ["deployment/aap-operator", "deployment/aap-operator-api"] {
        show(
            deployment,
            ns(&["logs", deployment, "--tail=60"]),
            Keep::All,
        );
    }
}

pub fn up() -> Result<()> {
    require_tools(JOB, &["docker", "kind", "kubectl", "helm", "curl"])?;
    let dir = root().join("dev/platform");
    let tmp = TempDir::new(JOB)?;
    let crds = chart(tmp.path(), "aap-operator-crds", "platform_crds_digest")?;
    let operator = chart(tmp.path(), "aap-operator", "platform_digest")?;

    let (_, listing) = Proc::new("kind").args(["get", "clusters"]).probe()?;
    if !has_cluster(&listing, CLUSTER) {
        let pins = parse_pins(&std::fs::read_to_string(root().join(UPSTREAM))?);
        must(
            Proc::new("kind")
                .args(["create", "cluster", "--config"])
                .arg(dir.join("kind-config.yaml"))
                .args(["--image", pin(&pins, "kind_node_image", UPSTREAM)?])
                .args(["--wait", "120s"]),
        )?;
    }
    for (tag, folder) in IMAGES {
        must(
            Proc::new("docker")
                .args(["build", "--quiet", "--tag", tag])
                .arg(root().join(folder)),
        )?;
        must(Proc::new("kind").args(["load", "docker-image", tag, "--name", CLUSTER]))?;
    }

    let kube = Kube::new(format!("kind-{CLUSTER}"));
    must(
        kube.helm()
            .args(["upgrade", "--install", "aap-operator-crds"])
            .arg(&crds)
            .args(["--namespace", NAMESPACE, "--create-namespace", "--wait"]),
    )?;
    let file = |name: &str| dir.join(name).display().to_string();
    kube.run(&["apply", "-f", &file("crds.yaml")])?;
    kube.run(&[
        "wait",
        "--for=condition=Established",
        "--timeout=60s",
        "crd/externalsecrets.external-secrets.io",
    ])?;
    kube.run(&["apply", "-f", &file("manifests.yaml")])?;
    kube.run(&[
        "-n",
        NAMESPACE,
        "rollout",
        "status",
        "deployment/mock-oidc",
        "--timeout=120s",
    ])?;
    // the issuer first: the API is ready once it has read the issuer's keys
    let installed = must(
        kube.helm()
            .args(["upgrade", "--install", "aap-operator"])
            .arg(&operator)
            .args(["--namespace", NAMESPACE, "--values"])
            .arg(dir.join("values.yaml"))
            .args(["--wait", "--timeout", "5m"]),
    );
    if installed.is_err() {
        diagnose(&kube);
        return Err(die(format!("{JOB}: the platform did not become ready")));
    }
    // the node lets the port through a moment after the API is ready; without a token its answer is 401
    let answers = poll(30, 1, || {
        let (_, status) = Proc::new("curl")
            .args(["-s", "-o", "/dev/null", "-w", "%{http_code}", "-m", "2"])
            .arg(format!("{API}/v1/me"))
            .probe()
            .ok()?;
        (status == "401").then_some(())
    });
    if answers.is_none() {
        diagnose(&kube);
        return Err(die(format!("{JOB}: {API} does not answer")));
    }
    println!("ok   the Platform API is on {API}");
    Ok(())
}

pub fn down() -> Result<()> {
    require_tools("platform-down", &["kind"])?;
    must(Proc::new("kind").args(["delete", "cluster", "--name", CLUSTER]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_chart_is_used_only_when_a_folder_is_named() {
        assert_eq!(local_chart(None, "aap-operator"), None);
        assert_eq!(local_chart(Some(""), "aap-operator"), None);
        assert_eq!(
            local_chart(Some("/charts"), "aap-operator"),
            Some(PathBuf::from("/charts/aap-operator"))
        );
    }

    #[test]
    fn the_pins_are_there_and_the_node_image_is_kagents() {
        let read = |file: &str| parse_pins(&std::fs::read_to_string(root().join(file)).unwrap());
        let pins = read(UPSTREAM);
        assert!(pins.contains_key("platform_version"));
        for key in ["platform_crds_digest", "platform_digest"] {
            let digest = &pins[key];
            assert_eq!(
                super::super::digests_in(digest),
                std::slice::from_ref(digest),
                "{key}"
            );
        }
        assert_eq!(
            pins["kind_node_image"],
            read("dev/kagent/UPSTREAM")["kind_node_image"]
        );
    }
}
