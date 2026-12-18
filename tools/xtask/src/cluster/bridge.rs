//! `cluster spike-bridge`: the bridge's proof (ADR 0101, amended 2026-11-30): the chart's own
//! injector objects in the bridge mode, on the controllers the cluster runs (`UPSTREAM.cluster`),
//! with an adam-shaped call: `X-Run-Id` and NO `Authorization` (`MODEL_AUTH=injector`).
//!
//! ```text
//! UPSTREAM_FILE=dev/agent-router-spike/UPSTREAM.cluster BRIDGE=1 cargo xtask cluster spike-up
//! cargo xtask cluster spike-bridge
//! cargo xtask cluster spike-down
//! ```
//!
//! What it asserts, with the model gateway's request journal (WireMock) as the witness:
//!
//! 1. a pod of the agents' namespace and labels, with no bearer, reaches the gateway; the gateway
//!    sees exactly one `Authorization`, the lease's, and the configured account header, the
//!    lease's; no `x-account-id`, no balance header;
//! 2. a client's own `Authorization` and account header are replaced, never merged;
//! 3. no run id, and a lease the broker refuses (410, 404), reach no gateway;
//! 4. the NetworkPolicy is the identity: a pod of the right labels in another namespace, and a pod
//!    of the right namespace with other labels, reach nothing and the journal does not move;
//! 5. the broker was asked with the injector's own token.

use anyhow::{Context, Result};

use super::journal::{Journal, jq_ok};
use super::spike::{CONTEXT, die_fail, die_fail as fail};
use super::{Background, Kube, Proc, parse_pins, pin, poll, require_tools, sleep};
use crate::util::{TempDir, root};

const GATEWAY_CLASS: &str = "apiVersion: gateway.networking.k8s.io/v1
kind: GatewayClass
metadata:
  name: eg
spec:
  controllerName: gateway.envoyproxy.io/gatewayclass-controller
";

const URL: &str = "http://bridge-injector-envoy.envoy-gateway-system.svc/v1/chat/completions";

/// The Python a caller pod runs: adam's call, the run id and the model header, and no
/// `Authorization` unless a `HEADER=VALUE` says so. It prints `CODE=<status>` or `CODE=ERR`.
pub fn caller_script(url: &str, run: &str, headers: &[String]) -> String {
    format!(
        "
import sys, urllib.request, urllib.error
h = {{'content-type': 'application/json', 'x-ai-eg-model': 'injector-model', 'X-Run-Id': '{run}'}}
for kv in '{extra}'.split(','):
    if '=' in kv:
        k, v = kv.split('=', 1); h[k] = v
r = urllib.request.Request('{url}', data=b'{{\"model\":\"injector-model\",\"messages\":[]}}', headers=h, method='POST')
try:
    print('CODE=%d' % urllib.request.urlopen(r, timeout=10).status)
except urllib.error.HTTPError as e:
    print('CODE=%d' % e.code)
except Exception:
    print('CODE=ERR')
",
        extra = headers.join(",")
    )
}

fn as_strs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

/// The four kubectl calls of one caller: start the pod detached, wait until it has finished, read its log, delete it.
pub fn caller_commands(
    ns: &str,
    name: &str,
    labels: &str,
    image: &str,
    script: &str,
) -> [Vec<String>; 4] {
    let v = |a: &[&str]| a.iter().map(|s| (*s).to_string()).collect::<Vec<String>>();
    let mut start = v(&["-n", ns, "run", name, "--restart=Never"]);
    start.push(format!("--labels={labels}"));
    start.push(format!("--image={image}"));
    start.extend(v(&["--command", "--", "python", "-c", script]));
    [
        start,
        v(&[
            "-n",
            ns,
            "wait",
            "--for=jsonpath={.status.phase}=Succeeded",
            &format!("pod/{name}"),
            "--timeout=120s",
        ]),
        v(&["-n", ns, "logs", &format!("pod/{name}")]),
        v(&[
            "-n",
            ns,
            "delete",
            "pod",
            name,
            "--wait=false",
            "--ignore-not-found",
        ]),
    ]
}

/// The status a caller pod printed: the last `CODE=` line (`sed -n 's/^CODE=//p' | tail -1`).
pub fn last_code(output: &str) -> String {
    output
        .lines()
        .filter_map(|l| l.strip_prefix("CODE="))
        .next_back()
        .unwrap_or("")
        .to_string()
}

struct Bridge {
    k: Kube,
    tmp: TempDir,
    journal: Journal,
    python_image: String,
    n: u32,
}

impl Bridge {
    /// One POST from a throwaway pod: the status, or `ERR`. The pod runs detached, then its log is read once it has
    /// finished: `kubectl run -i --rm` can miss the output of a container that exits before it attaches, which read as
    /// an empty status and failed the run at random.
    fn call(&mut self, ns: &str, labels: &str, run: &str, headers: &[String]) -> String {
        self.n += 1;
        let name = format!("caller-{}", self.n);
        let script = caller_script(URL, run, headers);
        let [start, wait, logs, delete] =
            caller_commands(ns, &name, labels, &self.python_image, &script);
        let output = (|| {
            self.k
                .probe(&as_strs(&start))
                .ok()
                .filter(|(c, _)| *c == 0)?;
            self.k
                .probe(&as_strs(&wait))
                .ok()
                .filter(|(c, _)| *c == 0)?;
            self.k.probe(&as_strs(&logs)).ok().map(|(_, o)| o)
        })();
        let _ = self.k.probe(&as_strs(&delete));
        output.map(|o| last_code(&o)).unwrap_or_default()
    }
}

pub fn run() -> Result<()> {
    require_tools("spike-bridge", &["kubectl", "helm", "jq", "curl"])?;
    let dir = root().join("dev/agent-router-spike");
    let pins_text =
        std::fs::read_to_string(dir.join("UPSTREAM.cluster")).context("read UPSTREAM.cluster")?;
    let pins = parse_pins(&pins_text);
    let eg_version = pin(&pins, "ENVOY_GATEWAY_VERSION", "UPSTREAM.cluster")?.to_string();
    let authorino = pin(&pins, "AUTHORINO_OPERATOR_VERSION", "UPSTREAM.cluster")?.to_string();
    let python_image = pin(&pins, "PYTHON_IMAGE", "UPSTREAM.cluster")?.to_string();
    let chart = root().join("deploy/chart");
    let k = Kube::new(CONTEXT);
    let tmp = TempDir::new("bridge")?;

    println!("--- the chart's injector objects, rendered in the bridge mode");
    k.apply_text(tmp.path(), GATEWAY_CLASS)?;
    let ns = k
        .kubectl()
        .args([
            "create",
            "namespace",
            "agents",
            "--dry-run=client",
            "-o",
            "yaml",
        ])
        .output()?;
    k.apply_text(tmp.path(), &ns)?;
    // The injector's token at the mock broker: a throwaway fixture (see manifests/15-broker.yaml).
    let secret = k
        .kubectl()
        .args([
            "-n",
            "default",
            "create",
            "secret",
            "generic",
            "bridge-injector-broker",
        ])
        .args([
            "--from-literal=token=spike-injector-token-NOT-A-DEPLOYMENT",
            "--dry-run=client",
            "-o",
            "yaml",
        ])
        .output()?;
    k.apply_text(tmp.path(), &secret)?;

    let render = Proc::new("helm")
        .args(["template", "bridge"])
        .arg(&chart)
        .args(["--namespace", "default", "-f"])
        .arg(chart.join("examples/netcup.values.yaml"))
        .arg("-f")
        .arg(chart.join("tests/injector-bridge.values.yaml"))
        .args([
            "--set",
            "fullnameOverride=bridge",
            "--set",
            "externalSecrets.enabled=false",
            "--set",
            "injector.upstream.url=http://spike-gateway.default.svc.cluster.local:80/v1",
            "--set",
            "injector.broker.url=http://spike-broker.default.svc.cluster.local:80",
        ])
        .output()?;
    let objects = crate::chart::golden_filter_injector(&render);
    if !objects.lines().any(|l| l == "kind: NetworkPolicy") {
        return Err(die_fail(
            "the render has no NetworkPolicy: the bridge mode did not render",
        ));
    }
    if !objects.lines().any(|l| l == "kind: AuthConfig") {
        return Err(die_fail("the render has no AuthConfig"));
    }
    k.apply_text(tmp.path(), &objects)?;

    // The operator makes the Deployment a moment after the Authorino object lands: wait for it to exist, then to be available.
    let _ = poll(60, 2, || {
        k.ok(&["-n", "default", "get", "deployment/bridge-authorino"])
            .then_some(())
    });
    k.run(&[
        "wait",
        "-n",
        "default",
        "deployment/bridge-authorino",
        "--for=condition=Available",
        "--timeout=5m",
    ])?;
    let label = "gateway.envoyproxy.io/owning-gateway-name=bridge-injector";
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
    println!("spike-bridge: the injector is up; the policy:");
    let policy = k.out(&[
        "-n",
        "envoy-gateway-system",
        "get",
        "networkpolicy",
        "bridge-injector-agents",
        "-o",
        "yaml",
    ])?;
    let mut on = false;
    for l in policy.lines() {
        on = on || l.starts_with("spec:");
        if on {
            println!("{l}");
        }
    }

    let _pf = Background::start(
        &k.kubectl().args([
            "-n",
            "default",
            "port-forward",
            "svc/spike-gateway",
            "18081:80",
        ]),
        None,
    )?;
    let _ = poll(30, 1, || {
        let (code, _) = Proc::new("curl")
            .args([
                "-fsS",
                "-o",
                "/dev/null",
                "http://127.0.0.1:18081/__admin/health",
            ])
            .probe()
            .ok()?;
        (code == 0).then_some(())
    });
    let mut b = Bridge {
        journal: Journal::new(tmp.path()),
        k: k.clone(),
        tmp,
        python_image,
        n: 0,
    };
    b.prove(&eg_version, &authorino)
}

impl Bridge {
    fn prove(&mut self, eg_version: &str, authorino: &str) -> Result<()> {
        let admitted = "app.kubernetes.io/part-of=adam";

        println!("--- adam's call: the run id and no Authorization, from the agents' namespace");
        let mut code = String::new();
        for i in 0..30 {
            code = self.call("agents", admitted, "run-1", &[]);
            if code == "200" {
                break;
            }
            if i < 29 {
                sleep(4);
            }
        }
        println!("run-1: HTTP {code}");
        if code != "200" {
            return Err(fail(format!(
                "adam's call (X-Run-Id, no bearer) did not reach the model: {code}"
            )));
        }
        let j = &self.journal;
        let auth = j.hval("run-1", "authorization")?;
        let acct = j.hval("run-1", "x-injected-account")?;
        println!("gateway saw: Authorization=[{auth}] x-injected-account=[{acct}]");
        if auth != "Bearer anr250-lease-marker-7f3c-run-1" {
            return Err(fail("the gateway did not receive the lease's key"));
        }
        if acct != "acct-run-1" {
            return Err(fail(
                "the gateway did not receive the lease's account in the configured header",
            ));
        }
        if j.hcount("run-1", "authorization")? != 1 {
            return Err(fail("the gateway received more than one Authorization"));
        }
        if j.hcount("run-1", "x-account-id")? != 0 {
            return Err(fail(
                "x-account-id is stamped though the header is configured",
            ));
        }
        if j.hcount("run-1", "x-budget-remaining")? != 0 {
            return Err(fail(
                "a balance header reached the gateway though no budget is read",
            ));
        }
        println!(
            "PASS: the lease's key and account arrive upstream, once, in the configured header"
        );

        println!("--- the broker was asked with the injector's own token");
        let last = self.k.out(&[
            "exec", "-n", "default", "deploy/spike-broker", "--", "python", "-c",
            "import urllib.request;print(urllib.request.urlopen(\"http://127.0.0.1:8080/__last\").read().decode())",
        ])?;
        let last = last.trim_end().to_string();
        println!("broker: {last}");
        if !jq_ok(self.tmp.path(), &last, ".injectorToken == true")? {
            return Err(fail("the broker was not asked with the injector's token"));
        }
        println!("PASS: the lookup carried the injector's token");

        println!("--- a client's own Authorization and account header are replaced, never merged");
        let code = self.call(
            "agents",
            admitted,
            "run-2",
            &[
                "Authorization=Bearer client-sent-DO-NOT-PASS".to_string(),
                "x-injected-account=acct-client-DO-NOT-PASS".to_string(),
            ],
        );
        println!("run-2: HTTP {code}");
        if code != "200" {
            return Err(fail(format!("run-2 did not reach the model: {code}")));
        }
        let j = &self.journal;
        if j.hval("run-2", "authorization")? != "Bearer anr250-lease-marker-7f3c-run-2" {
            return Err(fail("the client's Authorization survived"));
        }
        if j.hval("run-2", "x-injected-account")? != "acct-run-2" {
            return Err(fail("the client's account header survived"));
        }
        if j.hcount("run-2", "authorization")? != 1 {
            return Err(fail("two Authorization headers at the gateway"));
        }
        println!("PASS: the client cannot choose its key or its account");

        println!("--- a run the broker refuses reaches no gateway");
        for run in ["expired-run", "absent-run"] {
            let before = self.journal.count_for(run)?;
            let code = self.call("agents", admitted, run, &[]);
            let after = self.journal.count_for(run)?;
            println!("{run}: HTTP {code}, gateway requests {before} -> {after}");
            if !matches!(code.as_str(), "401" | "403") {
                return Err(fail(format!("{run} was not refused (got {code})")));
            }
            if before != after {
                return Err(fail(format!("{run} reached the gateway")));
            }
        }
        println!("PASS: a refused lease is refused at the injector");

        println!("--- no run id reaches no gateway");
        let before = self.journal.total()?;
        let code = self.call("agents", admitted, "", &[]);
        let after = self.journal.total()?;
        println!("no run id: HTTP {code}, gateway requests {before} -> {after}");
        if !matches!(code.as_str(), "401" | "403") {
            return Err(fail(format!(
                "a call with no run id was not refused (got {code})"
            )));
        }
        if before != after {
            return Err(fail("a call with no run id reached the gateway"));
        }
        println!("PASS: no run id, no call");

        println!("--- the NetworkPolicy is the identity (negative controls: the check can fail)");
        let before = self.journal.total()?;
        let code = self.call("default", admitted, "run-other-ns", &[]);
        println!("right labels, another namespace: {code}");
        if code != "ERR" {
            return Err(fail(format!(
                "a pod outside the agents' namespace reached the injector (got {code}); does the CNI enforce NetworkPolicy?"
            )));
        }
        let code = self.call("agents", "app=stranger", "run-other-pod", &[]);
        println!("right namespace, other labels: {code}");
        if code != "ERR" {
            return Err(fail(format!(
                "a pod of the agents' namespace with other labels reached the injector (got {code})"
            )));
        }
        let after = self.journal.total()?;
        if before != after {
            return Err(fail("a refused pod's call reached the gateway"));
        }
        println!("PASS: only the agents' pods reach the injector");

        println!(
            "spike-bridge: all checks passed (Envoy Gateway {eg_version}, Authorino operator {authorino})"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caller_runs_detached_and_its_log_is_read_after_it_finished() {
        let [start, wait, logs, delete] =
            caller_commands("agents", "caller-2", "a=b", "py:1", "print(1)");
        assert!(
            !start
                .iter()
                .any(|a| a == "-i" || a == "--rm" || a == "--attach"),
            "{start:?}"
        );
        assert_eq!(
            &start[..5],
            ["-n", "agents", "run", "caller-2", "--restart=Never"]
        );
        assert!(wait.contains(&"--for=jsonpath={.status.phase}=Succeeded".to_string()));
        assert_eq!(logs, ["-n", "agents", "logs", "pod/caller-2"]);
        assert!(
            delete.contains(&"caller-2".to_string())
                && delete.contains(&"--ignore-not-found".to_string())
        );
    }

    #[test]
    fn the_status_is_the_last_code_line_a_pod_printed() {
        assert_eq!(last_code("pod x deleted\nCODE=200\n"), "200");
        assert_eq!(last_code("CODE=ERR\nCODE=403\n"), "403");
        assert_eq!(last_code("no code here\n"), "");
        assert_eq!(last_code(""), "");
    }

    #[test]
    fn the_caller_sends_the_run_id_and_the_extra_headers_and_no_bearer_of_its_own() {
        let s = caller_script(
            "http://u/v1",
            "run-2",
            &["Authorization=Bearer x".into(), "a=b".into()],
        );
        assert!(s.contains("'X-Run-Id': 'run-2'"));
        assert!(s.contains("'Authorization=Bearer x,a=b'.split(',')"));
        assert!(s.contains("Request('http://u/v1'"));
        assert!(s.contains(r#"data=b'{"model":"injector-model","messages":[]}'"#));
        let plain = caller_script("http://u/v1", "run-1", &[]);
        assert!(plain.contains("''.split(',')"));
        assert!(!plain.contains("Authorization"));
    }

    #[test]
    fn the_gateway_class_is_the_one_envoy_gateway_serves() {
        assert!(
            GATEWAY_CLASS.contains("controllerName: gateway.envoyproxy.io/gatewayclass-controller")
        );
    }
}
