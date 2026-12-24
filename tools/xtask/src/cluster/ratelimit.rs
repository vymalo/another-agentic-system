//! `cargo xtask cluster ratelimit-e2e`: the chart's limit per client address (issue #284,
//! deploy/chart/README.md, "A limit per client at the edge"). Does the `Middleware` that
//! `ingress.rateLimit` renders, named on the chart's own `Ingress` by
//! `traefik.ingress.kubernetes.io/router.middlewares`, limit each client address in a real Traefik, and
//! only that address? The chart's two files are applied as the chart renders them (with the values of
//! deploy/chart/tests/ratelimit-e2e/values.yaml over examples/netcup.values.yaml). Traefik is the pinned
//! chart and image of UPSTREAM, the backend the pinned traefik/whoami, and the clients are three pods
//! with addresses of their own. `ratelimit-e2e render` needs only helm: it prints the objects and checks
//! them.
//!
//! The bucket is small so that a few requests fill it: 1 request per 10 s, burst 5 (the chart's
//! documented starting point is 20 per second and burst 50). A refused request is Traefik's 429. In
//! order:
//! 1. the Traefik chart, compared with its pinned SHA-256 and installed with the image pinned by digest
//!    and the entrypoints trusting X-Forwarded-For from the pods; three client pods and a backend behind
//!    the Service the chart's Ingress names; a self-signed certificate in the Secret the Ingress names; a
//!    second middleware of the "deployer", chained after ours, that adds a response header;
//! 2. the control, the limit OFF (the chart's default): the Ingress names only the deployer's
//!    middleware; twelve requests from client A are all 200 and carry the deployer's header, so every
//!    429 below comes from the chart's middleware;
//! 3. the limit ON at `sourceDepth: 0` (the address of the peer): once Traefik has the new Ingress (told
//!    by a third client, C, which has a bucket of its own), A sends twelve requests: the first five are
//!    200, the last is 429, with Retry-After and without the deployer's header (ours runs first). B is
//!    200 three times while A is refused. A is refused again with an X-Forwarded-For of its own choosing;
//! 4. `sourceDepth: 1` (the last address of X-Forwarded-For), where only the Middleware is applied again:
//!    A as address X is refused after five, A as Y is 200 (two addresses from one pod are two clients), B
//!    as X is refused (the bucket is the forwarded address, not the pod). Requests with no
//!    X-Forwarded-For all share one bucket: the failure the README warns of;
//! 5. depth 1 behind a Traefik that does not trust the pods: every client is one address.
//!
//! What it does NOT prove: the netcup Traefik (its version, whether it has
//! `providers.kubernetesCRD.safeNaming`, which changes the name the annotation must carry, its
//! `forwardedHeaders.trustedIPs`, what X-Forwarded-For holds behind its load balancer: open question 51),
//! the rate of the starting point under real traffic, two Traefik replicas (each keeps its own buckets),
//! an SSE stream (a request is counted when it arrives, by Traefik's design: read in its source), or the
//! Ingress's TLS through cert-manager.
//!
//! It runs only on a throwaway cluster that reaches docker.io: see [`super::throwaway`]. Needs kubectl,
//! helm, jq, curl, openssl, tar and sha256sum (or shasum). Variables: `RATELIMIT_E2E_NAMESPACE`
//! (ratelimit-e2e; Traefik goes in `<it>-traefik`), `RATELIMIT_E2E_ALLOW_ANY_CONTEXT`, `HELM_TIMEOUT`
//! (5m), `LIVE_TIMEOUT_SECS` (90, how long Traefik may take to apply a changed object).

use std::cell::Cell;
use std::fs;
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail, ensure};

use super::Proc;
use super::throwaway::{
    Lab, Scenario, chart, has, kinds, must, namespace, need, ok, pin, render, seconds, step, until,
};

pub const SCENARIO: Scenario = Scenario {
    name: "ratelimit-e2e",
    var: "RATELIMIT_E2E",
    does: "installs a Helm release, applies CRDs and deletes namespaces",
    spaces: &["", TRAEFIK],
    groups: &["traefik.io", "traefik.containo.us"],
    whose: "Traefik",
    refused: "this scenario installs Traefik itself and deletes those CRDs at the end, so it will not run over somebody's. Use a fresh cluster",
    helm_timeout: "5m",
    diagnostics,
    // The Ingress and the middlewares go with the namespace, while Traefik is there to see them go.
    drain: |lab| lab.delete_namespace(&lab.ns),
    run,
};

const TRAEFIK: &str = "-traefik";
const ANNOTATION: &str = "traefik.ingress.kubernetes.io/router.middlewares";
const DEPLOYER: &str = "e2e-deployer-header";
const DEPLOYER_HEADER: &str = "X-E2E-Deployer";
const HOST: &str = "ratelimit.e2e.test";
/// The bucket of the test. At this rate Traefik delays nothing (the delay it would add is capped at
/// half a second) and refuses the sixth request of a burst.
const AVERAGE: &str = "1";
const PERIOD: &str = "10s";
const BURST: usize = 5;
const EVERY: Duration = Duration::from_secs(2);

/// The limit of a render: off, or on at a depth.
type Limit = Option<u8>;

/// The chart's objects: the Ingress alone with the limit off (the chart renders no Middleware then, and
/// Helm refuses `--show-only` for a template that renders nothing), the Ingress and the Middleware with
/// it on. The deployer's own middleware is chained through ingress.annotations, as a deployment would.
fn render_chart(ns: &str, limit: Limit) -> Result<String> {
    let values = |file: &str| chart().join(file).display().to_string();
    let mut args: Vec<String> = [
        "-f",
        &values("examples/netcup.values.yaml"),
        "-f",
        &values("tests/ratelimit-e2e/values.yaml"),
        "--set-json",
        &format!(r#"ingress.annotations={{"{ANNOTATION}":"{ns}-{DEPLOYER}@kubernetescrd"}}"#),
        "--set",
        &format!("ingress.rateLimit.average={AVERAGE}"),
        "--set-string",
        &format!("ingress.rateLimit.period={PERIOD}"),
        "--set",
        &format!("ingress.rateLimit.burst={BURST}"),
        "--show-only",
        "templates/ingress.yaml",
        "--set",
        &format!("ingress.rateLimit.enabled={}", limit.is_some()),
    ]
    .map(String::from)
    .to_vec();
    if let Some(depth) = limit {
        args.extend([
            "--set".to_string(),
            format!("ingress.rateLimit.sourceDepth={depth}"),
            "--show-only".to_string(),
            "templates/ingress-ratelimit.yaml".to_string(),
        ]);
    }
    render(ns, &args)
}

/// The document of that kind (with its apiVersion) of a render, without the `---`.
fn doc_of(kind: &str, render: &str) -> String {
    let line = format!("kind: {kind}");
    render
        .split("---\n")
        .find(|doc| has(doc, &line))
        .unwrap_or_default()
        .to_string()
}

/// What the scenario reads of a render.
#[derive(Debug)]
struct Names {
    backend: String,
    tls_secret: String,
    /// Empty when the limit is off.
    middleware: String,
}

/// The value of the first line `key: value` after a line `after:`, whatever their indents.
fn following<'a>(text: &'a str, after: &str, key: &str) -> &'a str {
    text.lines()
        .map(str::trim)
        .skip_while(|l| *l != after)
        .find_map(|l| l.strip_prefix(key)?.strip_prefix(": "))
        .unwrap_or_default()
}

/// What the rest of the scenario depends on is in the render.
fn check_render(ns: &str, render: &str, limit: Limit) -> Result<Names> {
    let kinds = kinds(render);
    let of_kind = |kind: &str| kinds.iter().filter(|k| **k == kind).count();
    ensure!(
        of_kind("Ingress") == 1,
        "the render is not exactly one Ingress"
    );
    ensure!(
        has(render, &format!("    - host: \"{HOST}\"")),
        "the Ingress is not for the host {HOST}"
    );
    let ingress = doc_of("Ingress", render);
    let backend = following(&ingress, "service:", "name").to_string();
    ensure!(!backend.is_empty(), "the render has no backend service");
    let service = &ingress[ingress.find("service:").unwrap_or(0)..];
    let port = following(service, "port:", "name");
    ensure!(
        port == "http",
        "the Ingress's backend port is '{port}', not the named port http this scenario's Service has"
    );
    let value = |prefix: &str| {
        ingress
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .unwrap_or_default()
            .to_string()
    };
    let tls_secret = value("      secretName: ");
    ensure!(!tls_secret.is_empty(), "the Ingress has no TLS Secret name");
    let chain = value(&format!("    {ANNOTATION}: "));
    let deployers = format!("{ns}-{DEPLOYER}@kubernetescrd");
    let Some(depth) = limit else {
        ensure!(
            of_kind("Middleware") == 0,
            "the limit is off and the render has a Middleware"
        );
        ensure!(
            chain == deployers,
            "the limit is off and the Ingress's middlewares are '{chain}', not the deployer's alone"
        );
        return Ok(Names {
            backend,
            tls_secret,
            middleware: String::new(),
        });
    };
    ensure!(
        of_kind("Middleware") == 1,
        "the limit is on and the render is not exactly one Middleware"
    );
    let object = doc_of("Middleware", render);
    let middleware = object
        .lines()
        .find_map(|l| l.strip_prefix("  name: "))
        .unwrap_or_default()
        .to_string();
    ensure!(!middleware.is_empty(), "the Middleware has no name");
    let both = format!("{ns}-{middleware}@kubernetescrd,{deployers}");
    ensure!(
        chain == both,
        "the Ingress's middlewares are '{chain}', not ours then the deployer's: {both}"
    );
    for (what, line) in [
        ("average", format!("    average: {AVERAGE}")),
        ("period", format!("    period: \"{PERIOD}\"")),
        ("burst", format!("    burst: {BURST}")),
        ("depth", format!("        depth: {depth}")),
    ] {
        ensure!(
            has(&object, &line),
            "the Middleware's {what} is not that of the line '{}'",
            line.trim()
        );
    }
    Ok(Names {
        backend,
        tls_secret,
        middleware,
    })
}

/// The three renders of the scenario, checked, and the names in them.
struct Renders {
    off: String,
    depth0: String,
    depth1: String,
    names: Names,
}

fn renders(ns: &str) -> Result<Renders> {
    let off = render_chart(ns, None)?;
    check_render(ns, &off, None)?;
    let depth0 = render_chart(ns, Some(0))?;
    check_render(ns, &depth0, Some(0))?;
    let depth1 = render_chart(ns, Some(1))?;
    let names = check_render(ns, &depth1, Some(1))?;
    if doc_of("Ingress", &depth0) != doc_of("Ingress", &depth1) {
        bail!(
            "the Ingress differs between depth 0 and depth 1: the scenario applies only the Middleware for the second"
        );
    }
    Ok(Renders {
        off,
        depth0,
        depth1,
        names,
    })
}

pub fn render_only() -> Result<()> {
    need(&["helm"])?;
    let renders = renders(&namespace(&SCENARIO)?)?;
    eprintln!(
        "ok   limit off: the Ingress names the deployer's middleware alone, and no Middleware is made"
    );
    eprintln!(
        "ok   limit on, depth 0: the Middleware ({}) and an Ingress that names it, then the deployer's, in this order",
        renders.names.middleware
    );
    eprintln!("ok   limit on, depth 1: the same Ingress as at depth 0 (only the Middleware moves)");
    print!("{}", renders.depth1);
    Ok(())
}

fn diagnostics(lab: &Lab) {
    let yaml = |kind: &str, keep| lab.asks("", &["get", kind, "-o", "yaml"], keep);
    lab.group(
        "what the cluster says",
        vec![
            lab.asks(
                "",
                &[
                    "get",
                    "pods,svc,ingress,middlewares.traefik.io",
                    "-o",
                    "wide",
                ],
                0,
            ),
            yaml("ingress", 60),
            yaml("middlewares.traefik.io", 80),
            lab.asks("", &["get", "events", "--sort-by=.lastTimestamp"], 40),
        ],
    );
    lab.group(
        "traefik",
        vec![
            lab.asks(TRAEFIK, &["get", "pods,svc", "-o", "wide"], 0),
            lab.asks(TRAEFIK, &["logs", "deployment/traefik", "--tail=150"], 0),
        ],
    );
}

fn traefik_values(digest: &str, version: &str) -> String {
    format!(
        r#"image: {{digest: {digest}}}
versionOverride: {version}
service:
  spec:
    type: ClusterIP
providers:
  kubernetesIngress:
    publishedService:
      enabled: false
ports:
  web:
    forwardedHeaders:
      trustedIPs: ["0.0.0.0/0", "::/0"]
  websecure:
    forwardedHeaders:
      trustedIPs: ["0.0.0.0/0", "::/0"]
"#
    )
}

/// The client pods, the backend behind the Service the Ingress names, the deployer's middleware.
fn clients(backend: &str, curl_image: &str, whoami_image: &str) -> String {
    let pods: String = ["a", "b", "c"]
        .map(|c| {
            format!(
                r#"apiVersion: v1
kind: Pod
metadata:
  name: client-{c}
  labels: {{app: client}}
spec:
  terminationGracePeriodSeconds: 0
  containers:
    - name: curl
      image: {curl_image}
      command: ["sleep", "3600"]
---
"#
            )
        })
        .concat();
    format!(
        r#"{pods}apiVersion: apps/v1
kind: Deployment
metadata:
  name: whoami
spec:
  replicas: 1
  selector: {{matchLabels: {{app: whoami}}}}
  template:
    metadata:
      labels: {{app: whoami}}
    spec:
      containers:
        - name: whoami
          image: {whoami_image}
          ports: [{{containerPort: 80}}]
---
apiVersion: v1
kind: Service
metadata:
  name: {backend}
spec:
  selector: {{app: whoami}}
  ports:
    - name: http
      port: 80
      targetPort: 80
---
apiVersion: traefik.io/v1alpha1
kind: Middleware
metadata:
  name: {DEPLOYER}
spec:
  headers:
    customResponseHeaders:
      {DEPLOYER_HEADER}: chained
"#
    )
}

/// The requests of the client pods.
struct Clients<'a> {
    lab: &'a Lab,
    /// The address of Traefik's Service.
    ip: String,
}

impl Clients<'_> {
    /// `n` requests from the pod to the host through Traefik (https, the certificate not checked, the
    /// name resolved to Traefik's Service so that the SNI is the host): the status of each.
    fn fire(&self, client: &str, n: usize, headers: &[&str]) -> Result<Vec<String>> {
        const LOOP: &str = r#"
    n=$1; shift
    i=0
    while [ "$i" -lt "$n" ]; do
      curl -sk --max-time 10 -o /dev/null -w "%{http_code} " "$@"
      i=$((i + 1))
    done"#;
        let cmd = self
            .lab
            .kubectl()
            .args(["exec", &format!("client-{client}"), "--", "sh", "-c", LOOP])
            .args(["sh", &n.to_string()])
            .args(self.request(headers));
        // A request that got no answer is a 000, which the checks refuse.
        let (_, out, _) = cmd.capture()?;
        Ok(out.split_whitespace().map(str::to_string).collect())
    }

    fn request(&self, headers: &[&str]) -> Vec<String> {
        let mut args = vec!["--resolve".to_string(), format!("{HOST}:443:{}", self.ip)];
        for header in headers {
            args.extend(["-H".to_string(), (*header).to_string()]);
        }
        args.push(format!("https://{HOST}/"));
        args
    }

    /// The response headers of one request.
    fn head(&self, client: &str) -> Result<String> {
        let cmd = self
            .lab
            .kubectl()
            .args(["exec", &format!("client-{client}"), "--"])
            .args([
                "curl",
                "-sk",
                "--max-time",
                "10",
                "-D",
                "-",
                "-o",
                "/dev/null",
            ])
            .args(self.request(&[]));
        must(cmd, "the client got no response")
    }
}

/// Whether the response has the header (case does not matter).
fn has_header(head: &str, name: &str) -> bool {
    head.lines().any(|l| {
        l.split_once(':')
            .is_some_and(|(n, _)| n.eq_ignore_ascii_case(name))
    })
}

/// The first [`BURST`] statuses are 200, the last is 429, and at most one more is 200: a token may be
/// refilled in the seconds the loop takes, as the rate is one in ten.
fn burst_then_refused(what: &str, got: &[String], total: usize) -> Result<()> {
    let said = got.join(" ");
    ensure!(
        got.len() == total,
        "{what}: {} statuses ('{said}'), want {total}",
        got.len()
    );
    for (i, status) in got.iter().take(BURST).enumerate() {
        ensure!(
            status == "200",
            "{what}: request {} is not 200: '{said}'",
            i + 1
        );
    }
    ensure!(
        got.last().is_some_and(|s| s == "429"),
        "{what}: the last request is not 429: '{said}'"
    );
    let passed = got.iter().filter(|s| *s == "200").count();
    ensure!(
        passed <= BURST + 1,
        "{what}: {passed} requests were 200, the bucket holds {BURST}: '{said}'"
    );
    ok(format!("{what}: {said}"));
    Ok(())
}

fn all_are(what: &str, got: &[String], status: &str, n: usize) -> Result<()> {
    let said = got.join(" ");
    let want = vec![status; n].join(" ");
    ensure!(said == want, "{what}: '{said}', want '{want}'");
    ok(format!("{what}: {said}"));
    Ok(())
}

/// Eight requests of one bucket of which C has spent one token to find out, where a token comes back
/// every ten seconds: four to six 200s, and the last request refused.
fn one_bucket(got: &[String]) -> bool {
    let passed = got.iter().filter(|s| *s == "200").count();
    (4..=6).contains(&passed) && got.last().is_some_and(|s| s == "429")
}

fn run(lab: &Lab) -> Result<()> {
    let version = pin(SCENARIO.name, "traefik_version")?;
    let digest = pin(SCENARIO.name, "traefik_image_digest")?;
    let live = seconds("LIVE_TIMEOUT_SECS", 90)?;

    step("0. the Traefik chart, with the checksum of UPSTREAM, and the chart's objects");
    let archive = lab.download(SCENARIO.name, "traefik_chart", "traefik.tgz")?;
    let renders = renders(&lab.ns)?;
    let names = &renders.names;
    let off = lab.write("off.yaml", &renders.off)?;
    let on0 = lab.write("on0.yaml", &renders.depth0)?;
    // The Middleware alone, for the change of depth: the Ingress is the same at both depths.
    let mw1 = lab.write("mw1.yaml", &doc_of("Middleware", &renders.depth1))?;
    ok(format!(
        "the chart renders the Ingress ({}, TLS Secret {}) and, with the limit on, the Middleware {}",
        names.backend, names.tls_secret, names.middleware
    ));
    let values = lab.write("traefik-values.yaml", &traefik_values(&digest, &version))?;
    let values = values.display().to_string();

    step("1. Traefik, the clients, the backend, the certificate and the deployer's middleware");
    lab.make_namespaces()?;
    lab.install("traefik", &archive, TRAEFIK, &["-f", &values])?;
    lab.rollout(TRAEFIK, "traefik", 120, "Traefik did not roll out")?;
    let image = lab.image_of(TRAEFIK, "traefik")?;
    ensure!(
        image.ends_with(&format!("@{digest}")),
        "Traefik runs {image}, not the digest of UPSTREAM"
    );
    ok(format!("Traefik {version} runs {image}"));
    let mut clients_of = Clients {
        lab,
        ip: traefik_ip(lab)?,
    };
    ok(format!(
        "Traefik's Service is {} (ClusterIP: a pod's own address reaches Traefik unchanged)",
        clients_of.ip
    ));
    certificate(lab, &names.tls_secret)?;
    let objects = clients(
        &names.backend,
        &pin(SCENARIO.name, "curl_image")?,
        &pin(SCENARIO.name, "whoami_image")?,
    );
    lab.apply(&[&lab.write("clients.yaml", &objects)?])?;
    lab.k(
        &[
            "wait",
            "--for=condition=Ready",
            "pod/client-a",
            "pod/client-b",
            "pod/client-c",
            "--timeout=180s",
        ],
        "the client pods did not become ready",
    )?;
    lab.rollout("", "whoami", 180, "the backend did not roll out")?;
    ok(format!(
        "three client pods, the backend behind {}, the deployer's middleware {DEPLOYER}",
        names.backend
    ));

    step("2. the control: the limit is OFF (the chart's default)");
    lab.apply(&[&off])?;
    until(
        live,
        EVERY,
        &format!("Traefik to route {HOST} to the backend"),
        || {
            let got = clients_of.fire("c", 1, &[])?;
            Ok((got == ["200"], got.join(" ")))
        },
    )?;
    ok(format!("Traefik routes https://{HOST}/ to the backend"));
    let c = &clients_of;
    all_are(
        "limit off: twelve requests from client A",
        &c.fire("a", 12, &[])?,
        "200",
        12,
    )?;
    let head = c.head("a")?;
    ensure!(
        has_header(&head, DEPLOYER_HEADER),
        "limit off: the response has no {DEPLOYER_HEADER}: the deployer's middleware is not in the chain. Got: {head}"
    );
    ok(format!(
        "limit off: the deployer's middleware ran ({DEPLOYER_HEADER} on the response)"
    ));

    step("3. the limit ON, sourceDepth 0 (the address of the peer)");
    lab.apply(&[&on0])?;
    // C has a bucket of its own and is not used by the assertions.
    until(
        live,
        EVERY,
        "Traefik to apply the limit (a client sending 8 requests in a row to be refused)",
        || {
            let refused = c.fire("c", 8, &[])?.iter().any(|s| s == "429");
            Ok((refused, "client C was not refused yet".into()))
        },
    )?;
    ok(format!(
        "Traefik applies the Middleware {}",
        names.middleware
    ));
    depth_0(c)?;

    step("4. sourceDepth 1 (the last address of X-Forwarded-For): only the Middleware changes");
    lab.apply(&[&mw1])?;
    let third = Cell::new(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() % 250);
    // At depth 0 the bucket of C's own address is empty since step 3.
    until(
        live,
        EVERY,
        "Traefik to apply depth 1 (a client with a new forwarded address each time not to be refused)",
        || {
            third.set((third.get() + 1) % 250);
            let mut got = Vec::new();
            for j in 1..=8 {
                let from = format!("X-Forwarded-For: 198.51.{}.{j}", third.get());
                got.extend(c.fire("c", 1, &[&from])?);
            }
            let live = !got.iter().any(|s| s == "429");
            Ok((
                live,
                format!("client C was still refused: {}", got.join(" ")),
            ))
        },
    )?;
    ok("Traefik applies depth 1");
    depth_1(c)?;

    step(
        "5. depth 1 behind a Traefik that does not trust the pods (the failure the README warns of)",
    );
    // Traefik then drops X-Forwarded-For from every peer, so at depth 1 no request has a source and
    // every client is one address. This is what a limit at the wrong depth, or behind a proxy Traefik is
    // not told to trust, does.
    let untrusted = lab.write(
        "traefik-untrusted.yaml",
        "ports: {web: {forwardedHeaders: {trustedIPs: []}}, websecure: {forwardedHeaders: {trustedIPs: []}}}\n",
    )?;
    let untrusted = untrusted.display().to_string();
    lab.helm(
        "upgrade",
        "traefik",
        &archive,
        TRAEFIK,
        &["-f", &values, "-f", &untrusted],
    )?;
    lab.rollout(TRAEFIK, "traefik", 120, "Traefik did not roll out again")?;
    let args = lab.kube.kubectl().args([
        "-n",
        &lab.space(TRAEFIK),
        "get",
        "deployment",
        "traefik",
        "-o",
        "jsonpath={.spec.template.spec.containers[0].args}",
    ]);
    ensure!(
        !must(args, "no Deployment traefik")?.contains("forwardedHeaders.trustedIPs"),
        "Traefik still has trustedIPs after the upgrade"
    );
    clients_of.ip = traefik_ip(lab)?;
    let c = &clients_of;
    until(
        live,
        EVERY,
        &format!("the new Traefik to route {HOST}"),
        || {
            let got = c.fire("c", 1, &[])?;
            Ok((
                got == ["200"] || got == ["429"],
                format!("not routed yet: {}", got.join(" ")),
            ))
        },
    )?;
    ok("Traefik no longer trusts the pods' X-Forwarded-For");
    let mut mixed = Vec::new();
    for n in 1..=8 {
        mixed.extend(c.fire("a", 1, &[&format!("X-Forwarded-For: 203.0.113.{n}")])?);
    }
    let said = mixed.join(" ");
    ensure!(
        one_bucket(&mixed),
        "untrusted, depth 1: eight requests of eight forwarded addresses were '{said}': want four to six 200s and 429 at the end, the bucket of one address"
    );
    ok(format!(
        "untrusted, depth 1: eight requests of eight forwarded addresses share one bucket: {said}"
    ));
    all_are(
        "untrusted, depth 1: client B, with an address of its own in the header, is refused too",
        &c.fire("b", 2, &["X-Forwarded-For: 198.51.100.7"])?,
        "429",
        2,
    )?;

    step("done");
    ok(format!(
        "the chart's Middleware limits each client address in Traefik {version}: a bucket for each peer at depth 0, for each forwarded address at depth 1, one shared bucket when the header is missing or not trusted"
    ));
    Ok(())
}

fn traefik_ip(lab: &Lab) -> Result<String> {
    let cmd = lab.kube.kubectl().args([
        "-n",
        &lab.space(TRAEFIK),
        "get",
        "svc",
        "traefik",
        "-o",
        "jsonpath={.spec.clusterIP}",
    ]);
    let ip = must(cmd, "Traefik has no Service")?;
    ensure!(!ip.is_empty(), "Traefik's Service has no cluster address");
    Ok(ip)
}

/// A self-signed certificate for the test host, in the Secret the Ingress names.
fn certificate(lab: &Lab, secret: &str) -> Result<()> {
    let (key, crt) = (lab.file("tls.key"), lab.file("tls.crt"));
    let openssl = Proc::new("openssl")
        .args(["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout"])
        .arg(&key)
        .arg("-out")
        .arg(&crt)
        .args(["-days", "1", "-subj", &format!("/CN={HOST}")])
        .args(["-addext", &format!("subjectAltName=DNS:{HOST}")]);
    must(openssl, "openssl could not make the certificate")?;
    let create = lab
        .kubectl()
        .args(["create", "secret", "tls", secret, "--cert"])
        .arg(&crt)
        .arg("--key")
        .arg(&key);
    must(create, "cannot make the TLS Secret")?;
    fs::remove_file(key)?;
    Ok(())
}

fn depth_0(c: &Clients) -> Result<()> {
    burst_then_refused(
        "depth 0: client A, twelve requests",
        &c.fire("a", 12, &[])?,
        12,
    )?;
    let head = c.head("a")?;
    ensure!(
        head.lines().next().is_some_and(|l| l.contains(" 429")),
        "depth 0: client A is not refused again: {head}"
    );
    ensure!(
        has_header(&head, "retry-after"),
        "depth 0: the 429 has no Retry-After. Got: {head}"
    );
    ensure!(
        !has_header(&head, DEPLOYER_HEADER),
        "depth 0: the 429 carries the deployer's header: the deployer's middleware ran before ours"
    );
    ok(format!(
        "depth 0: the 429 has Retry-After and not {DEPLOYER_HEADER} (ours is first in the chain)"
    ));
    all_are(
        "depth 0: client B, three requests, while A is refused",
        &c.fire("b", 3, &[])?,
        "200",
        3,
    )?;
    let head = c.head("b")?;
    ensure!(
        has_header(&head, DEPLOYER_HEADER),
        "depth 0: client B's 200 has no {DEPLOYER_HEADER}: the chain stops at ours. Got: {head}"
    );
    ok("depth 0: a 200 passes ours and then the deployer's middleware");
    all_are(
        "depth 0: client A, forging X-Forwarded-For and X-Real-Ip, is still refused (at depth 0 the headers are not the source)",
        &c.fire(
            "a",
            2,
            &["X-Forwarded-For: 203.0.113.98", "X-Real-Ip: 203.0.113.98"],
        )?,
        "429",
        2,
    )
}

fn depth_1(c: &Clients) -> Result<()> {
    burst_then_refused(
        "depth 1: client A as 203.0.113.10, twelve requests",
        &c.fire("a", 12, &["X-Forwarded-For: 203.0.113.10"])?,
        12,
    )?;
    for (what, client, from, status, n) in [
        (
            "depth 1: client A, the same pod, as 203.0.113.11: its own bucket",
            "a",
            "203.0.113.11",
            "200",
            3,
        ),
        (
            "depth 1: client B as 203.0.113.10 is refused (the forwarded address is the bucket, not the pod)",
            "b",
            "203.0.113.10",
            "429",
            2,
        ),
        (
            "depth 1: client B as 203.0.113.12 (another pod, a new address) is 200",
            "b",
            "203.0.113.12",
            "200",
            2,
        ),
        (
            "depth 1: the last address of the list is the client: a fresh address first and A's exhausted one last is refused",
            "b",
            "198.51.100.200, 203.0.113.10",
            "429",
            2,
        ),
        (
            "depth 1: ... and A's exhausted address first and a fresh one last is 200",
            "b",
            "203.0.113.10, 198.51.100.201",
            "200",
            2,
        ),
    ] {
        let got = c.fire(client, n, &[&format!("X-Forwarded-For: {from}")])?;
        all_are(what, &got, status, n)?;
    }
    burst_then_refused(
        "depth 1: requests with no X-Forwarded-For share one bucket: client A fills it",
        &c.fire("a", 8, &[])?,
        8,
    )?;
    all_are(
        "depth 1: ... and client B, another pod with no header, is refused: a limit with the wrong address throttles everybody together",
        &c.fire("b", 2, &[])?,
        "429",
        2,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statuses(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_string).collect()
    }

    fn sample(depth: u8) -> String {
        format!(
            r#"---
# Source: ingress.yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: x
  annotations:
    {ANNOTATION}: n-limit@kubernetescrd,n-{DEPLOYER}@kubernetescrd
spec:
  tls:
    - hosts:
        - "{HOST}"
      secretName: x-tls
  rules:
    - host: "{HOST}"
      http:
        paths:
          - path: /
            backend:
              service:
                name: x-edge
                port:
                  name: http
---
apiVersion: traefik.io/v1alpha1
kind: Middleware
metadata:
  name: limit
spec:
  rateLimit:
    average: 1
    period: "10s"
    burst: 5
    sourceCriterion:
      ipStrategy:
        depth: {depth}
"#
        )
    }

    #[test]
    fn the_names_are_read_from_the_render() -> Result<()> {
        let names = check_render("n", &sample(1), Some(1))?;
        assert_eq!(names.backend, "x-edge");
        assert_eq!(names.tls_secret, "x-tls");
        assert_eq!(names.middleware, "limit");
        Ok(())
    }

    #[test]
    fn a_render_that_is_not_what_the_scenario_applies_is_refused() {
        let refusal = |render: &str, limit| {
            check_render("n", render, limit)
                .map(|_| String::new())
                .unwrap_or_else(|e| e.to_string())
        };
        let good = sample(1);
        for (render, limit, why) in [
            (good.clone(), Some(0), "the Middleware's depth"),
            (good.clone(), None, "the limit is off and the render has a"),
            (good.replace("burst: 5", "burst: 50"), Some(1), "burst"),
            (
                good.replace("n-limit@", "limit@"),
                Some(1),
                "not ours then the deployer's",
            ),
            (
                good.replace("name: http", "name: web"),
                Some(1),
                "the Ingress's backend port is 'web'",
            ),
            (good.replace("secretName", "x"), Some(1), "no TLS Secret"),
            (good.replace(HOST, "h"), Some(1), "not for the host"),
        ] {
            let said = refusal(&render, limit);
            assert!(said.contains(why), "{why}: {said}");
        }
    }

    #[test]
    fn a_burst_is_five_and_the_last_is_refused() {
        let passes = |text: &str, total| burst_then_refused("x", &statuses(text), total).is_ok();
        assert!(passes("200 200 200 200 200 429 429", 7));
        assert!(passes("200 200 200 200 200 429 200 429", 8));
        assert!(!passes("200 200 200 200 429 429", 6), "too early");
        assert!(!passes("200 200 200 200 200 200", 6), "never refused");
        assert!(!passes("200 200 200 200 200 200 200 429", 8), "too many");
        assert!(!passes("200 200 200 200 200 429", 7), "one is missing");
    }

    #[test]
    fn one_bucket_holds_four_to_six() {
        assert!(one_bucket(&statuses("200 200 200 200 429 429 429 429")));
        assert!(!one_bucket(&statuses("200 200 200 429 429 429 429 429")));
        assert!(!one_bucket(&statuses("200 200 200 200 200 200 200 200")));
        assert!(all_are("x", &statuses("429 200"), "429", 2).is_err());
    }

    #[test]
    fn a_header_is_found_in_any_case_and_by_its_whole_name() {
        let head = "HTTP/2 429\r\nretry-after: 9\r\nx-e2e-deployer-not: 1";
        assert!(has_header(head, "Retry-After"));
        assert!(!has_header(head, DEPLOYER_HEADER));
    }
}
