//! `cluster kagent-up` and `cluster kagent-down`: what `cargo xtask dev e2e kagent` needs on the Kubernetes
//! side (dev/README.md, "kagent"): a kind cluster, kagent and one agent, `kagent/hello`, on a
//! scripted OpenAI-compatible model. Safe to run again: every step is an upgrade or an apply.
//!
//! kagent 1.x runs each agent as an Actor of Agent Substrate, so its cluster is kagent's own CI
//! recipe (`.github/workflows/ci.yaml` of kagent v1.0.0-alpha8, job test-e2e) with three changes:
//! the images and charts are the published ones, no local registry and no MetalLB (the controller
//! is a NodePort the kind config maps), and every pin is in `dev/kagent/UPSTREAM`. kagent 0.10 runs
//! an agent as a Deployment: no Substrate, no feature gate, no gVisor, no CA pool.
//!
//! A chart is pulled by version and its digest is compared with the one in `UPSTREAM` first: a
//! different digest stops the job. Needs docker, kind, kubectl, helm, jq, curl and base64 (and
//! `kubectl-ate`, downloaded with its checksum unless it is on the PATH, for 1.x). Environment:
//! `KAGENT_DIAG=0` turns the diagnostics (what failed to become ready, the controller's log) off.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{
    Keep, Kube, Proc, chart_file, die, digest_of, helm_pull, must, parse_pins, pin, poll,
    require_tools, show,
};
use crate::util::{Refused, TempDir, root};

/// Which kagent a cluster runs and everything that differs between the two.
struct Variant {
    /// The kind cluster's name; its context is `kind-<name>`.
    cluster: &'static str,
    kind_config: &'static str,
    values: &'static str,
    manifests: &'static str,
    /// The pin keys of the chart version and the two digests.
    version_key: &'static str,
    crds_digest_key: &'static str,
    chart_digest_key: &'static str,
    /// The Agent kind as kubectl names it, how often (every 5 s) and for how long it is awaited.
    agent_kind: &'static str,
    ready_tries: u32,
    ready_minutes: u32,
    /// The kinds the diagnostics print, and whether they add the agent's own log.
    diag_kinds: &'static str,
    diag_agent_log: bool,
    card_url: &'static str,
    waiting_for: &'static str,
}

const V1: Variant = Variant {
    cluster: "kagent",
    kind_config: "kind-config.yaml",
    values: "kagent-values.yaml",
    manifests: "manifests.yaml",
    version_key: "kagent_version",
    crds_digest_key: "kagent_crds_digest",
    chart_digest_key: "kagent_digest",
    agent_kind: "agent",
    ready_tries: 120,
    ready_minutes: 10,
    diag_kinds: "agents,agenttemplates,harnesses,modelconfigs",
    diag_agent_log: false,
    card_url: "http://127.0.0.1:18083/agents/kagent/hello/.well-known/agent-card.json",
    waiting_for: "waiting for the agent kagent/hello to be Ready (it is compiled, prepared on a worker and snapshotted first)",
};

const V010: Variant = Variant {
    cluster: "kagent010",
    kind_config: "kind-config-0.10.yaml",
    values: "kagent-values-0.10.yaml",
    manifests: "manifests-0.10.yaml",
    version_key: "kagent010_version",
    crds_digest_key: "kagent010_crds_digest",
    chart_digest_key: "kagent010_digest",
    agent_kind: "agents.kagent.dev",
    ready_tries: 60,
    ready_minutes: 5,
    diag_kinds: "agents.kagent.dev,modelconfigs.kagent.dev",
    diag_agent_log: true,
    card_url: "http://127.0.0.1:18093/api/a2a/kagent/hello/.well-known/agent-card.json",
    waiting_for: "waiting for the agent kagent/hello to be Ready (the controller makes its Deployment from the runtime image)",
};

pub const KAGENT_CHART: &str = "ghcr.io/kagent-dev/kagent/helm/kagent";
pub const KAGENT_CRDS_CHART: &str = "ghcr.io/kagent-dev/kagent/helm/kagent-crds";
pub const SUBSTRATE_CHART: &str = "ghcr.io/kagent-dev/substrate/helm/substrate";
pub const SUBSTRATE_CRDS_CHART: &str = "ghcr.io/kagent-dev/substrate/helm/substrate-crds";

/// The kind cluster of a `KAGENT_VERSION`: 1.x (also when unset or empty) or 0.10.
pub fn cluster_of(version: Option<&str>) -> Result<&'static str> {
    match version.filter(|v| !v.is_empty()).unwrap_or("1.x") {
        "1.x" => Ok("kagent"),
        "0.10" => Ok("kagent010"),
        other => Err(Refused(format!(
            "kagent-down: KAGENT_VERSION is 1.x or 0.10, not '{other}'"
        ))
        .into()),
    }
}

/// A cluster of that name is in the output of `kind get clusters` (`grep -qx`).
pub fn has_cluster(listing: &str, name: &str) -> bool {
    listing.lines().any(|l| l == name)
}

pub fn down(version: Option<&str>) -> Result<()> {
    require_tools("kagent-down", &["kind"])?;
    let cluster = cluster_of(version)?;
    let (_, listing) = Proc::new("kind").args(["get", "clusters"]).probe()?;
    if has_cluster(&listing, cluster) {
        must(Proc::new("kind").args(["delete", "cluster", "--name", cluster]))
    } else {
        println!("no kind cluster named {cluster}");
        Ok(())
    }
}

/// The PEM of a certificate whose DER is given as base64: the same base64, in lines of 64
/// characters between the two markers (what `base64 --decode | openssl x509 -inform der -outform
/// pem` wrote).
pub fn pem_of(der_base64: &str) -> String {
    let b64: String = der_base64.chars().filter(|c| !c.is_whitespace()).collect();
    let mut out = String::from("-----BEGIN CERTIFICATE-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE-----\n");
    out
}

/// The text of the ConfigMap `ate-api-authentication` kagent's CI creates: ate-api checks actor
/// identities against the cluster's own service-account issuer.
pub fn ate_authentication() -> &'static str {
    "actorIdentityJWTProvider: kubernetes\n\
jwtProviders:\n\
- name: kubernetes\n\
\x20 issuer: https://kubernetes.default.svc\n\
\x20 audiences: [api.ate-system.svc]\n\
\x20 certificateAuthorityFile: /var/run/secrets/kubernetes.io/serviceaccount/ca.crt\n\
\x20 discoveryTokenFile: /var/run/secrets/kubernetes.io/serviceaccount/token\n"
}

/// The `--set` arguments of Substrate's chart: the same for the install and for the render of
/// `kagent-check`.
pub fn substrate_sets() -> [&'static str; 6] {
    [
        "--set-string",
        "ateApi.extraArgs[0]=--template-resync-interval=250ms",
        "--set",
        "credentialProvider.namespacePolicies[0].atespace=kagent",
        "--set",
        "credentialProvider.namespacePolicies[0].allowedNamespaces[0]=kagent",
    ]
}

/// The command that makes one pool of Substrate's identities.
pub fn ate_admin(ate: &Path, ctx: &str, what: &str, flags: &[&str]) -> Proc {
    Proc::new(ate)
        .args(["--context", ctx, "admin", what])
        .args(flags)
}

/// Pulls `oci://REF` at VERSION into `tmp`, compares its digest with the pin and returns the path
/// of the file (a different digest stops the job: the chart moved, or the pin is wrong).
pub fn pull_chart(
    tmp: &Path,
    pins: &BTreeMap<String, String>,
    reference: &str,
    version: &str,
    key: &str,
) -> Result<PathBuf> {
    let (worked, out) = helm_pull(&format!("oci://{reference}"), version, tmp, false)?;
    if !worked {
        return Err(die(format!(
            "helm pull {reference} {version} failed: {out}"
        )));
    }
    let digest = digest_of(&out).unwrap_or_default();
    let want = pin(pins, key, "dev/kagent/UPSTREAM")?;
    if digest != want {
        return Err(die(format!(
            "oci://{reference}:{version} has digest '{digest}', dev/kagent/UPSTREAM pins {want} ({key}): the chart moved, or the pin is wrong"
        )));
    }
    eprintln!("ok   oci://{reference}:{version} is {digest}");
    Ok(chart_file(tmp, reference, version))
}

struct Up<'a> {
    v: &'a Variant,
    kube: Kube,
    kdir: PathBuf,
    pins: BTreeMap<String, String>,
    tmp: TempDir,
}

const JOB: &str = "kagent-up";

impl Up<'_> {
    fn pin(&self, key: &str) -> Result<String> {
        pin(&self.pins, key, "dev/kagent/UPSTREAM").map(str::to_string)
    }

    fn diagnose(&self, what: &str) {
        eprintln!("{JOB}: {what}");
        if std::env::var("KAGENT_DIAG").as_deref() == Ok("0") {
            return;
        }
        let k = &self.kube;
        show(
            "pods",
            k.kubectl().args(["get", "pods", "-A", "-o", "wide"]),
            Keep::All,
        );
        show(
            if self.v.diag_agent_log {
                "the agent and its model"
            } else {
                "the agent, its template and its harness"
            },
            k.kubectl()
                .args(["-n", "kagent", "get", self.v.diag_kinds, "-o", "yaml"]),
            Keep::Head(200),
        );
        if !self.v.diag_agent_log {
            show(
                "worker pools",
                k.kubectl().args(["get", "workerpools", "-A"]),
                Keep::All,
            );
        }
        show(
            "events of kagent",
            k.kubectl()
                .args(["-n", "kagent", "get", "events", "--sort-by=.lastTimestamp"]),
            Keep::Tail(30),
        );
        show(
            "the controller's log",
            k.kubectl().args([
                "-n",
                "kagent",
                "logs",
                "deployment/kagent-controller",
                "--tail=80",
            ]),
            Keep::All,
        );
        if self.v.diag_agent_log {
            show(
                "the agent's log",
                k.kubectl()
                    .args(["-n", "kagent", "logs", "deployment/hello", "--tail=80"]),
                Keep::All,
            );
        }
    }

    fn cluster(&self) -> Result<()> {
        let (_, listing) = Proc::new("kind").args(["get", "clusters"]).probe()?;
        if has_cluster(&listing, self.v.cluster) {
            println!("ok   kind cluster {} exists", self.v.cluster);
        } else {
            must(
                Proc::new("kind")
                    .args(["create", "cluster", "--config"])
                    .arg(self.kdir.join(self.v.kind_config))
                    .args(["--image", &self.pin("kind_node_image")?, "--wait", "120s"]),
            )?;
        }
        self.kube.out(&["get", "--raw=/readyz"]).map(|_| ())
    }

    fn pull(&self, reference: &str, version: &str, key: &str) -> Result<PathBuf> {
        pull_chart(self.tmp.path(), &self.pins, reference, version, key)
    }

    /// The kagent charts, the node port and the controller; common to both lines.
    fn kagent(&self, crds: &Path, chart: &Path) -> Result<()> {
        let k = &self.kube;
        must(
            k.helm()
                .args(["upgrade", "--install", "kagent-crds"])
                .arg(crds)
                .args([
                    "--namespace",
                    "kagent",
                    "--create-namespace",
                    "--wait",
                    "--timeout",
                    "5m",
                    "--set",
                    "kmcp.enabled=false",
                ]),
        )?;
        let installed = must(
            k.helm()
                .args(["upgrade", "--install", "kagent"])
                .arg(chart)
                .args(["--namespace", "kagent", "--values"])
                .arg(self.kdir.join(self.v.values))
                .args(["--wait", "--timeout", "8m"]),
        );
        if installed.is_err() {
            self.diagnose("kagent did not become ready");
            return Err(die(""));
        }
        // The chart has no key for a nodePort: the one the kind config maps to the host and the card advertises.
        k.run(&[
            "-n",
            "kagent",
            "patch",
            "service",
            "kagent-controller",
            "-p",
            r#"{"spec":{"ports":[{"port":8083,"nodePort":30083}]}}"#,
        ])?;
        k.run(&[
            "-n",
            "kagent",
            "rollout",
            "status",
            "deployment/kagent-controller",
            "--timeout=180s",
        ])
    }

    /// The model, the agent, and the wait for the agent and its card.
    fn agent(&self) -> Result<()> {
        let k = &self.kube;
        let mappings = self.kdir.join("wiremock/mappings");
        let yaml = k
            .kubectl()
            .args([
                "-n",
                "kagent",
                "create",
                "configmap",
                "mock-model-mappings",
                "--from-file",
            ])
            .arg(&mappings)
            .args(["--dry-run=client", "-o", "yaml"])
            .output()?;
        k.apply_text(self.tmp.path(), &yaml)?;
        must(
            k.kubectl()
                .args(["apply", "-f"])
                .arg(self.kdir.join(self.v.manifests)),
        )?;
        k.run(&[
            "-n",
            "kagent",
            "rollout",
            "status",
            "deployment/mock-model",
            "--timeout=180s",
        ])?;

        println!("{}", self.v.waiting_for);
        let jsonpath = r#"jsonpath={.status.conditions[?(@.type=="Ready")].status}"#;
        let mut ready = String::new();
        let got = poll(self.v.ready_tries, 5, || {
            ready = k
                .probe(&[
                    "-n",
                    "kagent",
                    "get",
                    self.v.agent_kind,
                    "hello",
                    "-o",
                    jsonpath,
                ])
                .map(|(_, out)| out)
                .unwrap_or_default();
            (ready == "True").then_some(())
        });
        if got.is_none() {
            let shown = if ready.is_empty() { "unset" } else { &ready };
            self.diagnose(&format!(
                "the agent kagent/hello is not Ready after {} minutes (Ready={shown})",
                self.v.ready_minutes
            ));
            return Err(die(""));
        }
        println!("ok   agent kagent/hello is Ready");

        let card = self.v.card_url;
        let file = self.tmp.path().join("card.json");
        let served = poll(30, 2, || {
            let (code, _) = Proc::new("curl")
                .args(["-fsS", "--max-time", "5", "-o"])
                .arg(&file)
                .arg(card)
                .probe()
                .ok()?;
            (code == 0).then_some(())
        });
        if served.is_some() {
            let name = Proc::new("jq")
                .args(["-r", r#".name // "no name""#])
                .arg(&file)
                .output()
                .map(|s| s.trim_end().to_string())
                .unwrap_or_default();
            println!("ok   the card is served: {card} ({name})");
            return Ok(());
        }
        self.diagnose(&format!("the card of kagent/hello is not served at {card}"));
        Err(die(""))
    }

    /// Agent Substrate (kagent 1.x only): its CRDs and chart, the CA pools, the actor identity JWT
    /// pool and the authentication ConfigMap its API needs, then the rollout.
    fn substrate(&self, ctx: &str) -> Result<()> {
        let k = &self.kube;
        let version = self.pin("substrate_version")?;
        let crds = self.pull(SUBSTRATE_CRDS_CHART, &version, "substrate_crds_digest")?;
        let chart = self.pull(SUBSTRATE_CHART, &version, "substrate_digest")?;
        let ate = self.kubectl_ate(&version)?;

        must(
            k.helm()
                .args(["upgrade", "--install", "substrate-crds"])
                .arg(&crds)
                .args(["--namespace", "ate-system", "--create-namespace"]),
        )?;
        // Not --wait yet: the pools and secrets below are what the rollout waits for.
        must(
            k.helm()
                .args(["upgrade", "--install", "substrate"])
                .arg(&chart)
                .args(["--namespace", "ate-system"])
                .args(substrate_sets()),
        )?;
        let pools: [(&str, &[&str]); 5] = [
            (
                "make-ca-pool",
                &[
                    "--ca-id=1",
                    "--name=service-dns-ca-pool",
                    "--secret-namespace=podcertificate-controller-system",
                ],
            ),
            (
                "make-ca-pool",
                &[
                    "--ca-id=1",
                    "--name=pod-identity-ca-pool",
                    "--secret-namespace=podcertificate-controller-system",
                ],
            ),
            (
                "make-jwt-pool",
                &[
                    "--key-id=1",
                    "--name=actor-id-jwt-pool",
                    "--secret-namespace=ate-system",
                ],
            ),
            (
                "make-ca-pool",
                &[
                    "--ca-id=1",
                    "--name=actor-id-ca-pool",
                    "--secret-namespace=ate-system",
                ],
            ),
            (
                "make-ca-pool",
                &[
                    "--ca-id=1",
                    "--name=egress-mitm-ca-pool",
                    "--secret-namespace=ate-system",
                    "--key-type=ECDSAP256",
                ],
            ),
        ];
        for (what, flags) in pools {
            must(ate_admin(&ate, ctx, what, flags))?;
        }
        let tmp = self.tmp.path();
        let pool_b64 = k.out(&[
            "get",
            "secret",
            "actor-id-ca-pool",
            "-n",
            "ate-system",
            "-o",
            "jsonpath={.data.pool}",
        ])?;
        let pool_file = tmp.join("pool.b64");
        std::fs::write(&pool_file, pool_b64.trim())?;
        let pool_json = Proc::new("base64")
            .arg("--decode")
            .arg(&pool_file)
            .output()?;
        let json_file = tmp.join("pool.json");
        std::fs::write(&json_file, pool_json)?;
        let der = Proc::new("jq")
            .args(["-r", ".CAs[0].RootCertificateDER"])
            .arg(&json_file)
            .output()?;
        let crt = tmp.join("actor-id-ca.crt");
        std::fs::write(&crt, pem_of(&der))?;
        let secret = k
            .kubectl()
            .args([
                "-n",
                "ate-system",
                "create",
                "secret",
                "generic",
                "actor-id-ca-certs",
            ])
            .arg(format!("--from-file=ca.crt={}", crt.display()))
            .args(["--dry-run=client", "-o", "yaml"])
            .output()?;
        k.apply_text(tmp, &secret)?;
        // The same ConfigMap kagent's CI creates.
        let cm = k
            .kubectl()
            .args([
                "-n",
                "ate-system",
                "create",
                "configmap",
                "ate-api-authentication",
                "--dry-run=client",
                "-o",
                "yaml",
            ])
            .arg(format!(
                "--from-literal=authentication.yaml={}",
                ate_authentication()
            ))
            .output()?;
        k.apply_text(tmp, &cm)?;
        let rolled = must(k.helm().args(["upgrade", "substrate"]).arg(&chart).args([
            "--namespace",
            "ate-system",
            "--reuse-values",
            "--wait",
            "--timeout",
            "8m",
        ]));
        if rolled.is_err() {
            self.diagnose("Substrate did not become ready");
            return Err(die(""));
        }
        Ok(())
    }

    /// `kubectl-ate` from the PATH, or downloaded with its checksum checked.
    fn kubectl_ate(&self, substrate_version: &str) -> Result<PathBuf> {
        if let Some(p) = crate::util::which("kubectl-ate") {
            return Ok(p);
        }
        let ate = self.tmp.path().join("kubectl-ate");
        must(
            Proc::new("curl")
                .args(["-fsSL", "-o"])
                .arg(&ate)
                .arg(format!(
                    "https://github.com/kagent-dev/substrate/releases/download/v{substrate_version}/kubectl-ate-linux-amd64"
                )),
        )?;
        let out = Proc::new("sha256sum").arg(&ate).output()?;
        let sum = out.split_whitespace().next().unwrap_or("").to_string();
        let want = self.pin("kubectl_ate_sha256")?;
        if sum != want {
            return Err(die(format!(
                "{JOB}: kubectl-ate has sha256 {sum}, dev/kagent/UPSTREAM pins {want}"
            )));
        }
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&ate, std::fs::Permissions::from_mode(0o755))
            .with_context(|| format!("chmod +x {}", ate.display()))?;
        Ok(ate)
    }
}

pub fn up(version: &str) -> Result<()> {
    let (v, tools): (&Variant, &[&str]) = match version {
        "1.x" => (
            &V1,
            &["docker", "kind", "kubectl", "helm", "jq", "curl", "base64"],
        ),
        "0.10" => (&V010, &["docker", "kind", "kubectl", "helm", "jq", "curl"]),
        other => {
            return Err(
                Refused(format!("{JOB}: the version is 1.x or 0.10, not '{other}'")).into(),
            );
        }
    };
    require_tools(JOB, tools)?;
    let kdir = root().join("dev/kagent");
    let text = std::fs::read_to_string(kdir.join("UPSTREAM"))
        .with_context(|| format!("read {}", kdir.join("UPSTREAM").display()))?;
    let up = Up {
        v,
        kube: Kube::new(format!("kind-{}", v.cluster)),
        kdir,
        pins: parse_pins(&text),
        tmp: TempDir::new("kagent-up")?,
    };
    let kagent_version = up.pin(v.version_key)?;
    up.cluster()?;
    if version == "1.x" {
        up.substrate(&format!("kind-{}", v.cluster))?;
    }
    let crds = up.pull(KAGENT_CRDS_CHART, &kagent_version, v.crds_digest_key)?;
    let chart = up.pull(KAGENT_CHART, &kagent_version, v.chart_digest_key)?;
    up.kagent(&crds, &chart)?;
    up.agent()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cluster_follows_the_version_and_defaults_to_one_x() {
        assert_eq!(cluster_of(None).unwrap(), "kagent");
        assert_eq!(cluster_of(Some("")).unwrap(), "kagent");
        assert_eq!(cluster_of(Some("1.x")).unwrap(), "kagent");
        assert_eq!(cluster_of(Some("0.10")).unwrap(), "kagent010");
    }

    #[test]
    fn another_version_is_refused_with_exit_two() {
        let err = cluster_of(Some("2")).unwrap_err();
        let refused = err.downcast_ref::<Refused>().expect("a refusal");
        assert!(refused.0.contains("1.x or 0.10, not '2'"), "{}", refused.0);
    }

    #[test]
    fn a_cluster_is_found_by_its_whole_name() {
        assert!(has_cluster("kagent\nkagent010\n", "kagent"));
        assert!(has_cluster("kagent\nkagent010\n", "kagent010"));
        assert!(!has_cluster("kagent010\n", "kagent"));
        assert!(!has_cluster("", "kagent"));
    }

    #[test]
    fn a_der_certificate_becomes_a_pem_of_64_column_lines() {
        let der = "A".repeat(130);
        let pem = pem_of(&format!("{der}\n"));
        let lines: Vec<&str> = pem.lines().collect();
        assert_eq!(lines[0], "-----BEGIN CERTIFICATE-----");
        assert_eq!(lines[1].len(), 64);
        assert_eq!(lines[2].len(), 64);
        assert_eq!(lines[3].len(), 2);
        assert_eq!(lines[4], "-----END CERTIFICATE-----");
    }

    #[test]
    fn the_authentication_map_names_the_clusters_own_issuer() {
        let t = ate_authentication();
        assert!(t.starts_with(
            "actorIdentityJWTProvider: kubernetes\njwtProviders:\n- name: kubernetes\n"
        ));
        assert!(t.contains("\n  issuer: https://kubernetes.default.svc\n"));
        assert!(t.contains("\n  audiences: [api.ate-system.svc]\n"));
        assert!(t.ends_with("serviceaccount/token\n"));
    }

    #[test]
    fn substrate_is_installed_with_the_resync_interval_and_the_namespace_policy() {
        let sets = substrate_sets();
        assert_eq!(sets[0], "--set-string");
        assert_eq!(
            sets[1],
            "ateApi.extraArgs[0]=--template-resync-interval=250ms"
        );
        assert_eq!(
            sets[5],
            "credentialProvider.namespacePolicies[0].allowedNamespaces[0]=kagent"
        );
    }

    #[test]
    fn an_ate_admin_command_names_the_context_and_the_pool() {
        let c = ate_admin(
            Path::new("/t/kubectl-ate"),
            "kind-kagent",
            "make-ca-pool",
            &["--ca-id=1", "--name=x"],
        );
        assert_eq!(
            c.line(),
            "+ /t/kubectl-ate --context kind-kagent admin make-ca-pool --ca-id=1 --name=x"
        );
    }

    #[test]
    fn the_two_variants_use_their_own_pins_and_files() {
        assert_eq!(V1.version_key, "kagent_version");
        assert_eq!(V010.version_key, "kagent010_version");
        assert_eq!(V010.kind_config, "kind-config-0.10.yaml");
        assert_ne!(V1.card_url, V010.card_url);
    }
}
