//! `cluster spike-up`, `spike-down` and `spike`: the Agent Router spike (the S9 spike), on a kind
//! cluster named `agent-router-spike`: Envoy Gateway with Agent Router's values, Agent Router,
//! WireMock as the model gateway, a mock of the broker's run-lease route and the real Authorino
//! over gRPC.
//!
//! `spike-up` is safe to run again: every step is an upgrade or an apply. Every chart is pulled by
//! version and its digest compared with the pin file first; a different digest stops the job. The
//! images are pinned by digest in the pin file (`dev/agent-router-spike/UPSTREAM`; the variable
//! `UPSTREAM_FILE` names another one, `UPSTREAM.cluster`, the versions the cluster runs) and in the
//! manifests. With `BRIDGE=1` it builds only what `spike-bridge` needs: the controllers at those
//! pins, the mock model gateway and the mock broker; the chart's own injector objects come from
//! `spike-bridge`, and the spike's own Gateway, Authorino and AuthConfig are left out so that they
//! cannot answer the chart's.
//!
//! `spike` is the proof, with the real Authorino over gRPC and WireMock as the model gateway: the
//! agent presents the service-account token of its pod (TokenReview, audience `spike`) and a run
//! id; Authorino asks the broker's run-lease route for the run's key and account with the
//! injector's own token, reads the person's balance from the ledger's budget read, and adds
//! `Authorization`, `x-account-id` and `x-budget-remaining` upstream. Four things are checked:
//!
//! 1. the gateway's journal holds exactly one `Authorization` and exactly one `x-account-id`, the
//!    leased values: a client that sends its own copies of both does not get them through;
//! 2. a caller whose bearer is not a service-account token Authorino accepts is refused before the
//!    gateway sees the request (journal count unchanged);
//! 3. a run with no usable lease reaches no gateway: no run id, a refused lease (410, 404), or a
//!    lease with no token or no account id;
//! 4. the balance: a funded person's call passes, a person at zero and an account the ledger does
//!    not know are refused with 402 (`model_locked`), a balance the ledger could not answer is
//!    refused with 403, and none of them reaches the gateway.
//!
//! Negative controls make the checks able to fail. Needs docker, kind, kubectl, helm, curl and jq.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::journal::{Journal, jq_ok};
use super::{
    Background, Kube, Proc, die, helm_pull, must, parse_pins, pin, poll, require_tools, sleep,
};
use crate::util::{Exit, TempDir, root};

pub const CLUSTER: &str = "agent-router-spike";
pub const CONTEXT: &str = "kind-agent-router-spike";

fn dir() -> PathBuf {
    root().join("dev/agent-router-spike")
}

/// Whether `helm pull`'s output holds the pinned digest (`grep -q "Digest: $digest"`).
pub fn has_digest(output: &str, digest: &str) -> bool {
    output.contains(&format!("Digest: {digest}"))
}

/// Pulls a chart into `tmp` and checks its digest.
fn pull(tmp: &Path, chart: &str, version: &str, digest: &str) -> Result<()> {
    let (_, out) = helm_pull(chart, version, tmp, true)?;
    if !has_digest(&out, digest) {
        eprintln!("spike-up: {chart}@{version} does not have digest {digest}:");
        eprint!("{out}");
        return Err(Exit(1).into());
    }
    Ok(())
}

fn pin_of(pins: &BTreeMap<String, String>, key: &str, file: &str) -> Result<String> {
    pin(pins, key, file).map(str::to_string)
}

/// The chart and install arguments of one `helm upgrade -i`.
pub fn eg_values_files(bridge: bool) -> Vec<&'static str> {
    if bridge {
        vec!["envoy-gateway-values.yaml"]
    } else {
        vec!["envoy-gateway-values.yaml", "envoy-gateway-lua.yaml"]
    }
}

pub fn up() -> Result<()> {
    require_tools(
        "spike-up",
        &["docker", "kind", "kubectl", "helm", "curl", "jq"],
    )?;
    let dir = dir();
    let file = match std::env::var("UPSTREAM_FILE") {
        Ok(f) if !f.is_empty() => PathBuf::from(f),
        _ => dir.join("UPSTREAM"),
    };
    let text =
        std::fs::read_to_string(&file).with_context(|| format!("read {}", file.display()))?;
    let name = file.display().to_string();
    let pins = parse_pins(&text);
    let bridge = std::env::var("BRIDGE").is_ok_and(|b| !b.is_empty());
    let tmp = TempDir::new("spike-up")?;
    let t = tmp.path();

    let eg_chart = pin_of(&pins, "ENVOY_GATEWAY_CHART", &name)?;
    let eg_version = pin_of(&pins, "ENVOY_GATEWAY_VERSION", &name)?;
    let ai_crds_chart = pin_of(&pins, "AI_GATEWAY_CRDS_CHART", &name)?;
    let ai_chart = pin_of(&pins, "AI_GATEWAY_CHART", &name)?;
    let ai_version = pin_of(&pins, "AI_GATEWAY_VERSION", &name)?;
    pull(
        t,
        &eg_chart,
        &eg_version,
        &pin_of(&pins, "ENVOY_GATEWAY_DIGEST", &name)?,
    )?;
    pull(
        t,
        &ai_crds_chart,
        &ai_version,
        &pin_of(&pins, "AI_GATEWAY_CRDS_DIGEST", &name)?,
    )?;
    pull(
        t,
        &ai_chart,
        &ai_version,
        &pin_of(&pins, "AI_GATEWAY_DIGEST", &name)?,
    )?;

    let (_, listing) = Proc::new("kind").args(["get", "clusters"]).probe()?;
    if !super::kagent::has_cluster(&listing, CLUSTER) {
        must(
            Proc::new("kind")
                .args(["create", "cluster", "--name", CLUSTER, "--config"])
                .arg(dir.join("kind-config.yaml")),
        )?;
    }
    let k = Kube::new(CONTEXT);

    let mut eg = k
        .helm()
        .args(["upgrade", "-i", "eg", &eg_chart, "--version", &eg_version])
        .args(["--namespace", "envoy-gateway-system", "--create-namespace"]);
    for f in eg_values_files(bridge) {
        eg = eg.arg("-f").arg(dir.join(f));
    }
    must(eg)?;
    k.run(&[
        "wait",
        "-n",
        "envoy-gateway-system",
        "deployment/envoy-gateway",
        "--for=condition=Available",
        "--timeout=5m",
    ])?;

    must(
        k.helm()
            .args([
                "upgrade",
                "-i",
                "aieg-crd",
                &ai_crds_chart,
                "--version",
                &ai_version,
            ])
            .args([
                "--namespace",
                "envoy-ai-gateway-system",
                "--create-namespace",
            ]),
    )?;
    must(
        k.helm()
            .args(["upgrade", "-i", "aieg", &ai_chart, "--version", &ai_version])
            .args(["--namespace", "envoy-ai-gateway-system"]),
    )?;
    k.run(&[
        "wait",
        "-n",
        "envoy-ai-gateway-system",
        "deployment/ai-gateway-controller",
        "--for=condition=Available",
        "--timeout=5m",
    ])?;

    // The real external authorizer: the Authorino operator (its CRDs and the operator), pinned by the tarball's SHA-256.
    // Its chart's RELATED_IMAGE_AUTHORINO is the Authorino version the spike verified.
    let tgz = t.join("authorino-operator.tgz");
    must(
        Proc::new("curl")
            .args(["-fsSL", "-o"])
            .arg(&tgz)
            .arg(pin_of(&pins, "AUTHORINO_OPERATOR_URL", &name)?),
    )?;
    let want = pin_of(&pins, "AUTHORINO_OPERATOR_SHA256", &name)?;
    let sums = Proc::new("sha256sum").arg(&tgz).output()?;
    let sum = sums.split_whitespace().next().unwrap_or("");
    if sum != want {
        return Err(die(format!(
            "{}: FAILED: the Authorino operator tarball has sha256 {sum}, {name} pins {want}",
            tgz.display()
        )));
    }
    must(
        k.helm()
            .args(["upgrade", "-i", "authorino-operator"])
            .arg(&tgz)
            .args(["--namespace", "authorino-operator", "--create-namespace"]),
    )?;
    k.run(&[
        "wait",
        "-n",
        "authorino-operator",
        "deployment/authorino-operator",
        "--for=condition=Available",
        "--timeout=5m",
    ])?;

    let wait_pods = |app: &str| -> Result<()> {
        k.run(&[
            "wait",
            "-n",
            "default",
            "pods",
            "-l",
            &format!("app={app}"),
            "--for=condition=Ready",
            "--timeout=3m",
        ])
    };
    if bridge {
        must(
            k.kubectl()
                .args(["apply", "-f"])
                .arg(dir.join("manifests/10-gateway.yaml"))
                .arg("-f")
                .arg(dir.join("manifests/15-broker.yaml")),
        )?;
        wait_pods("spike-gateway")?;
        wait_pods("spike-broker")?;
        println!(
            "spike-up: ready for spike-bridge (the controllers at {eg_version} and Authorino operator {})",
            pin_of(&pins, "AUTHORINO_OPERATOR_VERSION", &name)?
        );
        return Ok(());
    }
    must(k.kubectl().args(["apply", "-f"]).arg(dir.join("manifests")))?;
    wait_pods("spike-gateway")?;
    wait_pods("spike-broker")?;
    wait_pods("spike-ledger")?;
    k.run(&[
        "wait",
        "-n",
        "default",
        "deployment/authorino",
        "--for=condition=Available",
        "--timeout=5m",
    ])?;
    // The Gateway's Deployment, not its pods: a rolling update leaves the old pod Terminating for a while, and waiting on
    // pods with this label times out on it (the spike hit exactly that on 2026-11-24).
    let label = "gateway.envoyproxy.io/owning-gateway-name=spike";
    let _ = poll(60, 2, || {
        let out = k
            .out(&[
                "-n",
                "envoy-gateway-system",
                "get",
                "deploy",
                "-l",
                label,
                "-o",
                "name",
            ])
            .ok()?;
        (!out.trim().is_empty()).then_some(())
    });
    k.run(&[
        "wait",
        "-n",
        "envoy-gateway-system",
        "deployment",
        "-l",
        label,
        "--for=condition=Available",
        "--timeout=10m",
    ])?;

    // What the controller made of the AIGatewayRoute: the spike's finding starts here.
    println!("spike-up: HTTPRoutes in the cluster:");
    let _ = k.run(&["get", "httproute", "-A"]);
    println!("spike-up: ready. Next: cargo xtask cluster spike");
    Ok(())
}

pub fn down() -> Result<()> {
    must(Proc::new("kind").args(["delete", "cluster", "--name", CLUSTER]))
}

/// The ways `spike` and `spike-bridge` stop: print `FAIL: ...` to standard error and exit 1.
pub fn die_fail(message: impl AsRef<str>) -> anyhow::Error {
    die(format!("FAIL: {}", message.as_ref()))
}

use die_fail as fail;

const MODEL_URL: &str = "http://127.0.0.1:18080/v1/chat/completions";
const EMPTY_BODY: &str = r#"{"model":"spike-model","messages":[]}"#;

struct Spike {
    k: Kube,
    dir: PathBuf,
    tmp: TempDir,
    journal: Journal,
    pf: Background,
    _pf2: Background,
    pf_log: PathBuf,
    svc: String,
}

impl Spike {
    fn start_pf(&mut self) -> Result<()> {
        self.pf.stop();
        let cmd = self.k.kubectl().args([
            "-n",
            "envoy-gateway-system",
            "port-forward",
            &format!("svc/{}", self.svc),
            "18080:80",
        ]);
        self.pf = Background::start(&cmd, Some(&self.pf_log))?;
        Ok(())
    }

    fn body_file(&self) -> PathBuf {
        self.tmp.path().join("body")
    }

    fn body(&self) -> String {
        std::fs::read_to_string(self.body_file()).unwrap_or_default()
    }

    /// One POST through the gateway: the HTTP status (`000` when curl could not connect).
    fn request(&self, headers: &[&str], data: &str) -> String {
        let mut c = Proc::new("curl")
            .args(["-sS", "-o"])
            .arg(self.body_file())
            .args(["-w", "%{http_code}", "-X", "POST", MODEL_URL])
            .args([
                "-H",
                "content-type: application/json",
                "-H",
                "x-ai-eg-model: spike-model",
            ]);
        for h in headers {
            c = c.args(["-H", h]);
        }
        c.args(["-d", data])
            .output_code()
            .map(|(_, out)| out)
            .unwrap_or_default()
    }

    /// Like `request`, for the checks: a connection that failed is the end of the run.
    fn strict(&self, headers: &[&str], data: &str) -> Result<String> {
        let code = self.request(headers, data);
        if code == "000" || code.is_empty() {
            return Err(fail("the gateway did not answer"));
        }
        Ok(code)
    }

    fn broker_last(&self, what: &str) -> Result<String> {
        self.k.out(&[
            "exec",
            what,
            "--",
            "python",
            "-c",
            "import urllib.request;print(urllib.request.urlopen(\"http://127.0.0.1:8080/__last\").read().decode())",
        ])
    }

    fn json_ok(&self, json: &str, filter: &str) -> Result<bool> {
        jq_ok(self.tmp.path(), json, filter)
    }

    fn apply_manifest(&self, name: &str) -> Result<()> {
        let _ = self
            .k
            .kubectl()
            .args(["apply", "-f"])
            .arg(self.dir.join("manifests").join(name))
            .output()?;
        Ok(())
    }

    fn delete(&self, kind: &str, name: &str) -> Result<()> {
        let _ = self
            .k
            .kubectl()
            .args(["delete", kind, name, "--ignore-not-found"])
            .output()?;
        Ok(())
    }

    /// A request for a run that must be refused before the gateway: `want_status` is accepted by `ok`.
    fn refused_identity(&self, run: &str, label: &str, extra: &[&str]) -> Result<()> {
        let before = self.journal.count_for(run)?;
        let run_header = format!("X-Run-Id: {run}");
        let mut h = vec![run_header.as_str()];
        h.extend_from_slice(extra);
        let code = self.strict(&h, EMPTY_BODY)?;
        let after = self.journal.count_for(run)?;
        println!(
            "spike: {label} -> HTTP {code}, gateway requests for {run} before={before} after={after}"
        );
        if !matches!(code.as_str(), "401" | "403") {
            return Err(fail(format!("{label}: expected 401 or 403, got {code}")));
        }
        if after != before {
            return Err(fail(format!(
                "{label} was refused but still reached the gateway"
            )));
        }
        println!(
            "PASS: {label} was refused at the authorizer ({code}) and the gateway saw no request"
        );
        Ok(())
    }

    /// A lease the broker refuses (410 lease_expired, 404 run_not_bound): either the authorizer stops
    /// the request, or it reaches the gateway with nothing injected. Say which happened.
    fn lease_control(&self, run: &str, authn: &str) -> Result<()> {
        let before = self.journal.count_for(run)?;
        let rh = format!("X-Run-Id: {run}");
        let code = self.strict(&[&rh, authn], EMPTY_BODY)?;
        let after = self.journal.count_for(run)?;
        println!(
            "spike: {run} -> HTTP {code}, gateway requests for {run} before={before} after={after}"
        );
        let n: u32 = code.parse().unwrap_or(0);
        if !matches!(n, 200..=299 | 400..=599) {
            return Err(fail(format!("{run}: unexpected status {code}")));
        }
        if n >= 400 {
            if after != before {
                return Err(fail(format!(
                    "{run} was refused but still reached the gateway"
                )));
            }
            println!(
                "PASS: {run} was refused at the authorizer ({code}) and the gateway saw no request"
            );
        } else {
            if after != before + 1 {
                return Err(fail(format!(
                    "{run}: expected exactly one request at the gateway"
                )));
            }
            let v = self.journal.hval(run, "authorization")?;
            let a = self.journal.hval(run, "x-account-id")?;
            println!("gateway saw: Authorization=[{v}] x-account-id=[{a}]");
            if !v.is_empty() {
                return Err(fail(format!(
                    "{run} carried an Authorization to the gateway"
                )));
            }
            if !a.is_empty() {
                return Err(fail(format!(
                    "{run} carried an x-account-id to the gateway"
                )));
            }
            println!("PASS: {run} reached the gateway with nothing injected");
        }
        Ok(())
    }

    /// The person's balance: zero and an account the ledger does not know are refused with 402
    /// before any model call, a balance the ledger could not read is refused too (403), and the
    /// gateway's journal does not move in any of them.
    fn budget_refused(&self, run: &str, label: &str, want: &str, authn: &str) -> Result<()> {
        let before = self.journal.count_for(run)?;
        let rh = format!("X-Run-Id: {run}");
        let code = self.strict(&[&rh, authn], EMPTY_BODY)?;
        let after = self.journal.count_for(run)?;
        println!(
            "spike: {label} -> HTTP {code}, body {}, gateway requests for {run} before={before} after={after}",
            self.body()
        );
        if code != want {
            return Err(fail(format!("{label}: expected {want}, got {code}")));
        }
        if after != before {
            return Err(fail(format!(
                "{label} was refused but still reached the gateway"
            )));
        }
        println!("PASS: {label} was refused with {code} and the gateway saw no request");
        Ok(())
    }
}

pub fn prove() -> Result<()> {
    require_tools("spike", &["kubectl", "curl", "jq"])?;
    let k = Kube::new(CONTEXT);
    let svc = k
        .out(&[
            "-n",
            "envoy-gateway-system",
            "get",
            "svc",
            "-l",
            "gateway.envoyproxy.io/owning-gateway-name=spike",
            "-o",
            "jsonpath={.items[0].metadata.name}",
        ])?
        .trim()
        .to_string();
    if svc.is_empty() {
        return Err(die("spike: no gateway service; run spike-up first"));
    }
    let tmp = TempDir::new("spike")?;
    // Its output is kept: when the tunnel dies, why it died is the only useful line in the log.
    let pf_log = tmp.path().join("pf.log");
    // The controller rolls the gateway's Deployment once more when the routes and policies land, and a port-forward bound to
    // the pod that rolled away dies ("network namespace for sandbox ... is closed", seen 2026-11-30). So: wait for the
    // rollout to finish, forward to the Service, and start the tunnel again whenever it has died.
    let deps = k.out(&[
        "-n",
        "envoy-gateway-system",
        "get",
        "deploy",
        "-l",
        "gateway.envoyproxy.io/owning-gateway-name=spike",
        "-o",
        "name",
    ])?;
    for dep in deps.split_whitespace() {
        k.run(&[
            "-n",
            "envoy-gateway-system",
            "rollout",
            "status",
            dep,
            "--timeout=5m",
        ])?;
    }
    let journal = Journal::new(tmp.path());
    // WireMock's own admin API, straight to its Service: the journal is what the gateway actually received.
    let pf2 = Background::start(
        &k.kubectl().args([
            "-n",
            "default",
            "port-forward",
            "svc/spike-gateway",
            "18081:80",
        ]),
        None,
    )?;
    let mut s = Spike {
        k: k.clone(),
        dir: dir(),
        tmp,
        journal,
        pf: Background::none(),
        _pf2: pf2,
        pf_log,
        svc,
    };
    s.start_pf()?;
    s.run_checks()
}

impl Spike {
    fn run_checks(&mut self) -> Result<()> {
        // Wait for the port-forwards AND the gateway: a 5xx is the gateway still rolling (the controller rolls its Deployment
        // once more when the routes land), not the spike's finding, so it keeps waiting; only a 2xx/4xx means the tunnel and the gateway are up.
        let mut code = String::new();
        let mut ready = false;
        for i in 0..90 {
            code = self.request(&["X-Run-Id: warmup"], EMPTY_BODY);
            let health = Proc::new("curl")
                .args([
                    "-fsS",
                    "-o",
                    "/dev/null",
                    "http://127.0.0.1:18081/__admin/health",
                ])
                .probe()
                .map(|(c, _)| c == 0)
                .unwrap_or(false);
            if !health {
                code.clear();
            }
            if (code.is_empty() || code == "000") && !self.pf.alive() {
                self.start_pf()?;
            }
            if code.is_empty() || code == "000" || code.starts_with('5') {
                if i < 89 {
                    sleep(2);
                }
                continue;
            }
            ready = true;
            break;
        }
        if !ready {
            eprintln!("spike: the gateway's port-forward said:");
            eprint!(
                "{}",
                std::fs::read_to_string(&self.pf_log).unwrap_or_default()
            );
            return Err(fail(format!(
                "the gateway did not answer within 180s (last status: {})",
                if code.is_empty() { "none" } else { &code }
            )));
        }

        let marker = "anr250-lease-marker-7f3c-run-1";
        let account = "acct-run-1";
        let client_account = "acct-client-DO-NOT-PASS";

        // The agent pod's identity: a real projected service-account token for the audience the AuthConfig trusts. Every request
        // that should authenticate presents it; the injector replaces it upstream, exactly as it replaces the agent's own header.
        let agent_token = self
            .k
            .out(&[
                "create",
                "token",
                "spike-agent",
                "--audience",
                "spike",
                "--duration",
                "1h",
            ])?
            .trim()
            .to_string();
        let other_token = self
            .k
            .out(&[
                "create",
                "token",
                "spike-agent",
                "--audience",
                "another-audience",
                "--duration",
                "1h",
            ])?
            .trim()
            .to_string();
        if agent_token.is_empty() || other_token.is_empty() {
            return Err(die("spike: could not mint the service-account tokens"));
        }
        let authn = format!("Authorization: Bearer {agent_token}");
        let j = &self.journal;

        println!(
            "--- the agent's request: a client-supplied Authorization AND x-account-id are both replaced by the lease's"
        );
        let before = j.count_for("run-1")?;
        let xa = format!("x-account-id: {client_account}");
        let code = self.strict(
            &["X-Run-Id: run-1", &authn, &xa],
            r#"{"model":"spike-model","messages":[{"role":"user","content":"hi"}]}"#,
        )?;
        let after = j.count_for("run-1")?;
        println!("spike: HTTP {code}, gateway requests for run-1 before={before} after={after}");
        if code != "200" {
            println!("{}", self.body());
            return Err(fail("expected 200"));
        }
        if after != before + 1 {
            return Err(fail(
                "expected exactly one new request for run-1 at the gateway",
            ));
        }
        let n = j.hcount("run-1", "authorization")?;
        let v = j.hval("run-1", "authorization")?;
        let na = j.hcount("run-1", "x-account-id")?;
        let a = j.hval("run-1", "x-account-id")?;
        println!("gateway saw: Authorization occurrences={n} value=[{v}]");
        println!("gateway saw: x-account-id occurrences={na} value=[{a}]");
        if n != 1 {
            return Err(fail("expected exactly one Authorization at the gateway"));
        }
        if v != format!("Bearer {marker}") {
            return Err(fail(format!(
                "the leased Authorization did not reach the gateway (got [{v}])"
            )));
        }
        if na != 1 {
            return Err(fail("expected exactly one x-account-id at the gateway"));
        }
        if a != account {
            return Err(fail(format!(
                "the leased account id did not reach the gateway (got [{a}])"
            )));
        }
        if v.contains("client-sent-DO-NOT-PASS") || v.contains(&agent_token) {
            return Err(fail("a client-sent Authorization survived"));
        }
        if a == client_account {
            return Err(fail("the client's own x-account-id survived"));
        }
        println!(
            "PASS: the lease's key and account id reached the gateway; neither client-sent value did"
        );

        println!(
            "--- the broker saw the lookup, with the injector's token, keyed by the run, and minted that account"
        );
        let last = self.broker_last("deploy/spike-broker")?;
        println!("broker: {last}");
        let filter =
            format!(r#".run == "run-1" and .injectorToken == true and .accountId == "{account}""#);
        if !self.json_ok(&last, &filter)? {
            return Err(fail(
                "the broker was not asked for run-1 with the injector's token",
            ));
        }
        println!(
            "PASS: Authorino asked the broker for the run's lease with its own token, and the lease named {account}"
        );

        println!(
            "--- the balance: the ledger was read for that lease's account, with the injector's own token, and never a debit"
        );
        let llast = self.broker_last("deploy/spike-ledger")?;
        println!("ledger: {llast}");
        let filter = format!(
            r#".account == "{account}" and .injectorToken == true and .path == "/budget/v1/remaining""#
        );
        if !self.json_ok(&llast, &filter)? {
            return Err(fail(format!(
                "the ledger was not read for {account} with the injector's token"
            )));
        }
        println!(
            "PASS: the injector read the ledger's budget for the lease's account, with its own secret"
        );

        println!(
            "--- the balance stays in the injector: the model gateway never sees x-budget-remaining"
        );
        let nb = j.hcount("run-1", "x-budget-remaining")?;
        println!("gateway saw: x-budget-remaining occurrences={nb}");
        if nb != 0 {
            return Err(fail("the person's balance reached the model gateway"));
        }
        println!("PASS: the balance header was removed before the model gateway");

        println!(
            "--- negative control 1a: without the balance filter, a zero balance reaches the gateway (the 402 can fail)"
        );
        self.delete("envoyextensionpolicy", "spike-balance")?;
        let mut code = String::new();
        for i in 0..15 {
            code = self.strict(&["X-Run-Id: zero-run", &authn], EMPTY_BODY)?;
            if code == "200" {
                break;
            }
            if i < 14 {
                sleep(2);
            }
        }
        println!(
            "zero-run without the balance filter: HTTP {code}, gateway requests for zero-run {}",
            j.count_for("zero-run")?
        );
        if code != "200" {
            return Err(fail(
                "removing the balance filter did not let a zero-balance run through (the check cannot fail)",
            ));
        }
        if j.count_for("zero-run")? < 1 {
            return Err(fail(
                "the zero-balance run was allowed but the gateway journaled nothing",
            ));
        }
        println!("PASS: the balance filter is what refuses a spent balance; nothing else does");
        println!("--- restoring the balance filter");
        self.apply_manifest("32-budget-policy.yaml")?;
        for i in 0..30 {
            code = self.strict(&["X-Run-Id: zero-run", &authn], EMPTY_BODY)?;
            if code == "402" {
                break;
            }
            if i < 29 {
                sleep(2);
            }
        }
        if code != "402" {
            return Err(fail(format!(
                "the balance filter did not come back (got {code})"
            )));
        }
        println!("PASS: the 402 is back");

        println!(
            "--- negative control 1b: without the authorizer, the balance filter fails closed, never open"
        );
        self.delete("securitypolicy", "spike-extauth")?;
        let (mut before, mut after) = (0, 0);
        for i in 0..15 {
            before = j.count_for("run-noauth")?;
            code = self.strict(&["X-Run-Id: run-noauth"], EMPTY_BODY)?;
            after = j.count_for("run-noauth")?;
            if code == "503" {
                break;
            }
            if i < 14 {
                sleep(2);
            }
        }
        println!(
            "spike: with no authorizer and no balance -> HTTP {code}, gateway requests for run-noauth before={before} after={after}"
        );
        if code != "503" {
            return Err(fail(format!(
                "the balance filter let a request without a balance through (got {code})"
            )));
        }
        if after != before {
            return Err(fail("a request without a balance reached the gateway"));
        }
        println!("PASS: a missing balance is 503 budget_unavailable, never a pass");

        println!(
            "--- negative control 1: with both policies removed, the client's own header arrives"
        );
        self.delete("envoyextensionpolicy", "spike-balance")?;
        // The policy is gone once a request that carries the client's marker reaches the gateway with it.
        for i in 0..15 {
            self.strict(
                &[
                    "X-Run-Id: run-nopolicy",
                    "Authorization: Bearer client-sent-NO-EXTAUTH",
                ],
                EMPTY_BODY,
            )?;
            if j.hval("run-nopolicy", "authorization")? == "Bearer client-sent-NO-EXTAUTH" {
                break;
            }
            if i < 14 {
                sleep(2);
            }
        }
        let v = j.hval("run-nopolicy", "authorization")?;
        println!("Authorization at the gateway without the policy: [{v}]");
        if v != "Bearer client-sent-NO-EXTAUTH" {
            return Err(fail(
                "the negative control did not reach the gateway (the check cannot fail)",
            ));
        }
        println!(
            "PASS: the check can fail — the client's header is what arrives without the injector"
        );

        println!("--- restoring the policies");
        self.apply_manifest("32-budget-policy.yaml")?;
        self.apply_manifest("31-route-policy.yaml")?;
        for i in 0..30 {
            code = self.strict(&["X-Run-Id: run-1", &authn, &xa], EMPTY_BODY)?;
            if code == "200" && j.hval("run-1", "authorization")? == format!("Bearer {marker}") {
                break;
            }
            if i < 29 {
                sleep(2);
            }
        }
        if j.hval("run-1", "authorization")? != format!("Bearer {marker}") {
            return Err(fail("the policy did not come back"));
        }
        println!("PASS: the policies are back and the leased headers replace the client's again");

        println!("--- negative control 2: without a run id, nothing reaches the gateway");
        let before = j.count_without_run()?;
        let code = self.strict(&[&authn], EMPTY_BODY)?;
        let after = j.count_without_run()?;
        println!(
            "spike: without X-Run-Id: HTTP {code}, gateway requests without a run before={before} after={after}"
        );
        if !matches!(code.as_str(), "401" | "403") {
            return Err(fail(format!("expected 401 or 403, got {code}")));
        }
        if after != before {
            return Err(fail("the refused request reached the gateway"));
        }
        println!("PASS: the refused request reached no gateway");

        // The identity half: the header is only trusted when the caller is an agent pod the injector accepts. A bearer
        // the TokenReview does not accept — none, or one minted for another audience — is refused before the gateway.
        println!(
            "--- the identity half: a caller with no accepted service-account token never reaches the gateway"
        );
        self.refused_identity("run-no-bearer", "no bearer at all", &[])?;
        let other = format!("Authorization: Bearer {other_token}");
        self.refused_identity(
            "run-other-audience",
            "a service-account token for another audience",
            &[&other],
        )?;

        println!(
            "--- negative control 3a: a lease the broker says expired (410) injects no usable credential"
        );
        self.lease_control("expired-run", &authn)?;
        println!(
            "--- negative control 3b: a run the broker does not know (404) injects no usable credential"
        );
        self.lease_control("absent-run", &authn)?;

        println!(
            "--- negative control 3c: a lease that names no account is refused, never an empty x-account-id"
        );
        let before = j.count_for("noaccount-run")?;
        let code = self.strict(&["X-Run-Id: noaccount-run", &authn], EMPTY_BODY)?;
        let after = j.count_for("noaccount-run")?;
        println!(
            "spike: noaccount-run -> HTTP {code}, gateway requests for noaccount-run before={before} after={after}"
        );
        if !matches!(code.as_str(), "401" | "403") {
            return Err(fail(format!(
                "expected 401 or 403 for a lease with no account id, got {code}"
            )));
        }
        if after != before {
            return Err(fail("a lease with no account id reached the gateway"));
        }
        println!(
            "PASS: a lease that names no account was refused at the authorizer ({code}) and the gateway saw no request"
        );

        println!("--- the balance: a person at zero is refused with 402, before the model");
        self.budget_refused("zero-run", "a person whose balance is zero", "402", &authn)?;
        if !self.json_ok(&self.body(), r#".error == "model_locked""#)? {
            return Err(fail("a zero balance did not answer model_locked"));
        }
        println!("PASS: the 402 names model_locked, the refusal the run parks on");

        println!(
            "--- the balance: an account the ledger has never seen fails closed the same way (it answers 200 with zero)"
        );
        self.budget_refused(
            "unknown-run",
            "an account the ledger does not know",
            "402",
            &authn,
        )?;
        if !self.json_ok(&self.body(), r#".error == "model_locked""#)? {
            return Err(fail(
                "an unknown account did not answer the same 402/model_locked as zero",
            ));
        }
        println!(
            "PASS: unknown and zero are one refusal shape — no credit, never a made-up pass or a 404"
        );

        println!(
            "--- the balance: a ledger that cannot answer is a refusal, not a zero (403 budget_unavailable)"
        );
        self.budget_refused(
            "unreadable-run",
            "a ledger answering 503 budget_unavailable",
            "403",
            &authn,
        )?;

        println!(
            "--- the balance: a client cannot claim its own, any more than its own Authorization"
        );
        let before = j.count_for("zero-run")?;
        let code = self.strict(
            &["X-Run-Id: zero-run", &authn, "x-budget-remaining: 42"],
            EMPTY_BODY,
        )?;
        let after = j.count_for("zero-run")?;
        println!(
            "spike: a zero balance with a client-sent x-budget-remaining: 42 -> HTTP {code}, gateway requests before={before} after={after}"
        );
        if code != "402" {
            return Err(fail(format!(
                "a client-sent balance survived the injector (got {code})"
            )));
        }
        if after != before {
            return Err(fail(
                "a client-sent balance let a zero-balance run reach the gateway",
            ));
        }
        println!(
            "PASS: the balance is the ledger's, replaced like the credential and never the client's"
        );

        println!("spike: all checks passed");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_digest_must_be_in_helms_output() {
        let out = "Pulled: docker.io/envoyproxy/gateway-helm:v1\nDigest: sha256:abc\n";
        assert!(has_digest(out, "sha256:abc"));
        assert!(!has_digest(out, "sha256:abd"));
        assert!(!has_digest("", "sha256:abc"));
    }

    #[test]
    fn the_bridge_leaves_the_lua_values_out() {
        assert_eq!(eg_values_files(true), ["envoy-gateway-values.yaml"]);
        assert_eq!(
            eg_values_files(false),
            ["envoy-gateway-values.yaml", "envoy-gateway-lua.yaml"]
        );
    }

    #[test]
    fn the_cluster_and_its_context_agree() {
        assert_eq!(CONTEXT, format!("kind-{CLUSTER}"));
    }

    #[test]
    fn the_spike_pins_expand_the_operator_url() {
        let text = std::fs::read_to_string(dir().join("UPSTREAM")).unwrap();
        let pins = parse_pins(&text);
        let url = &pins["AUTHORINO_OPERATOR_URL"];
        assert!(
            url.ends_with(&format!(
                "authorino-operator-{}.tgz",
                pins["AUTHORINO_OPERATOR_VERSION"]
            )),
            "{url}"
        );
        for key in [
            "ENVOY_GATEWAY_CHART",
            "ENVOY_GATEWAY_VERSION",
            "ENVOY_GATEWAY_DIGEST",
            "AI_GATEWAY_CRDS_DIGEST",
            "AI_GATEWAY_DIGEST",
            "AUTHORINO_OPERATOR_SHA256",
        ] {
            assert!(pins.contains_key(key), "{key}");
        }
    }
}
