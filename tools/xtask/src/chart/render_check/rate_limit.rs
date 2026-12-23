//! A limit per client address at the Ingress (issue #284): `ingress.rateLimit`, off by default.
//!
//! Off: not a trace of it, and the Ingress is what it was (the deployer's annotations as written). On: a
//! Traefik `RateLimit` middleware with the numbers, and the Ingress names it in
//! `traefik.ingress.kubernetes.io/router.middlewares` as `<namespace>-<name>@kubernetescrd`, ours first,
//! the deployer's entries after it. The numbers are refused when they mean nothing (0 is "no limit" to
//! Traefik), whether the limit is on or not. tests/ratelimit-e2e/ asks a real Traefik.

use anyhow::{Context, Result};

use super::text::{all_in, awk_out, count, doc, has, lacks, line_after};
use super::{Chart, Plan};
use super::{bare, grep, spec, tool};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let rl_values = file("tests/ratelimit.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "rate limit off (default): no Middleware and no Traefik custom resource of any kind",
        spec(&[]),
        |out| lacks(out, r#"^apiVersion: traefik\.io/"#),
    );
    plan.check(
        "rate limit off (default): the Ingress names no middleware",
        spec(&[]),
        |out| {
            lacks(
                &doc(out, "Ingress", "another-agentic"),
                r#"router\.middlewares"#,
            )
        },
    );
    plan.check(
        "rate limit off (default): the Ingress's annotations are the issuer's alone",
        spec(&[]),
        rl_issuer_alone,
    );
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: the limit is off by default", move || {
            let values = std::fs::read_to_string(&values).context("read values.yaml")?;
            Ok(grep(
                &["-qx"],
                "    enabled: false",
                &grep(&["-A2"], "^  rateLimit:$", &values)?.1,
            )?
            .0)
        });
    }
    rl_deployer_kept_off(
        plan,
        "rate limit off: the deployer's own router.middlewares is kept as written",
    );
    rl_no_ingress_no_middleware(
        plan,
        "rate limit off, ingress off: renders, with neither a Middleware nor an Ingress",
    );
    plan.require(spec(&["-f", &rl_values]));
    plan.check(
        "rate limit on: one Middleware, traefik.io/v1alpha1",
        spec(&["-f", &rl_values]),
        |out| {
            Ok(count(out, "^kind: Middleware$", 1)?
                && has(out, r#"^apiVersion: traefik\.io/v1alpha1$"#)?)
        },
    );
    plan.check(
        "rate limit on: average, period and burst are the values'",
        spec(&["-f", &rl_values]),
        |out| {
            all_in(
                out,
                &[
                    "^    average: 7$",
                    r#"^    period: "500ms"$"#,
                    "^    burst: 11$",
                ],
            )
        },
    );
    plan.check(
        "rate limit on: ... average first, under rateLimit",
        spec(&["-f", &rl_values]),
        |out| line_after(out, "^  rateLimit:$", 1, "^    average: 7$"),
    );
    plan.check(
        "rate limit on: ... the period follows the average",
        spec(&["-f", &rl_values]),
        |out| line_after(out, "^    average: 7$", 1, r#"^    period: "500ms"$"#),
    );
    plan.check(
        "rate limit on: ... the burst follows the period",
        spec(&["-f", &rl_values]),
        |out| line_after(out, r#"^    period: "500ms"$"#, 1, "^    burst: 11$"),
    );
    plan.check("rate limit on: the source is the address at depth 1 of X-Forwarded-For (sourceCriterion.ipStrategy.depth)", spec(&["-f", &rl_values]), |out| { line_after(out, "^    sourceCriterion:$", 2, "^        depth: 1$") });
    plan.check(
        "rate limit on: ... the criterion holds the strategy",
        spec(&["-f", &rl_values]),
        |out| line_after(out, "^    sourceCriterion:$", 1, "^      ipStrategy:$"),
    );
    plan.check("rate limit on: the Middleware has no namespace of its own (Helm gives it the release's, as the Ingress's)", spec(&["-f", &rl_values]), rl_no_namespace);
    plan.check("rate limit on: the Ingress names the middleware as <namespace>-<name>@kubernetescrd, and it is the Middleware that was made", spec(&["-f", &rl_values]), rl_names_its_middleware);
    plan.check(
        "rate limit on: one router.middlewares annotation in the render, on the chart's Ingress",
        spec(&["-f", &rl_values]),
        rl_one_annotation,
    );
    plan.check(
        "rate limit on: no IngressRoute and no second middleware",
        spec(&["-f", &rl_values]),
        |out| lacks(out, "^kind: (IngressRoute|MiddlewareTCP)$"),
    );
    plan.check(
        "rate limit on: the chart adds no access log of its own",
        spec(&["-f", &rl_values]),
        |out| lacks(out, "(accesslog|accessLog)"),
    );
    // the deployer's own middlewares: ours first in one comma-separated value, theirs after it, as written; their other annotations stay
    plan.require(spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"sec-headers@kubernetescrd,auth-fwd@kubernetescrd","example.org/keep":"yes"}"#]));
    plan.check("rate limit on, the deployer chains middlewares: ours first, then theirs as written, in one value", spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"sec-headers@kubernetescrd,auth-fwd@kubernetescrd","example.org/keep":"yes"}"#]), |out| rl_annotation_is(out, ",sec-headers@kubernetescrd,auth-fwd@kubernetescrd"));
    plan.check("rate limit on, the deployer chains middlewares: one router.middlewares annotation, never two", spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"sec-headers@kubernetescrd,auth-fwd@kubernetescrd","example.org/keep":"yes"}"#]), rl_one_annotation);
    plan.check("rate limit on, the deployer chains middlewares: their other annotations are kept", spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"sec-headers@kubernetescrd,auth-fwd@kubernetescrd","example.org/keep":"yes"}"#]), |out| { has(&doc(out, "Ingress", "another-agentic"), r#"^    example.org/keep: "?yes"?$"#) });
    plan.check("rate limit on, the deployer chains middlewares: the issuer annotation is kept", spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"sec-headers@kubernetescrd,auth-fwd@kubernetescrd","example.org/keep":"yes"}"#]), |out| { has(&doc(out, "Ingress", "another-agentic"), r#"cert-manager.io/cluster-issuer: "cert-cloudflare""#) });
    plan.require(spec(&[
        "-f",
        &rl_values,
        "--set-json",
        r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":""}"#,
    ]));
    plan.check(
        "rate limit on, the deployer's value is empty: ours alone, no trailing comma",
        spec(&[
            "-f",
            &rl_values,
            "--set-json",
            r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":""}"#,
        ]),
        |out| rl_annotation_is(out, ""),
    );
    plan.require(spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"  one@kubernetescrd  "}"#]));
    plan.check("rate limit on, the deployer's value has spaces around it: trimmed, ours first", spec(&["-f", &rl_values, "--set-json", r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":"  one@kubernetescrd  "}"#]), |out| rl_annotation_is(out, ",one@kubernetescrd"));
    plan.require(spec(&["-f", &rl_values, "--set", "fullnameOverride=shop"]));
    plan.check(
        "rate limit on, another release name: the Middleware is named for it",
        spec(&["-f", &rl_values, "--set", "fullnameOverride=shop"]),
        |out| count(out, "^  name: shop-ratelimit$", 1),
    );
    plan.check("rate limit on, another release name: ... and the annotation names that one", spec(&["-f", &rl_values, "--set", "fullnameOverride=shop"]), |out| { Ok(grep(&["-Fq"], "traefik.ingress.kubernetes.io/router.middlewares: another-agentic-system-shop-ratelimit@kubernetescrd", out)?.0) });
    // the documented starting point is what `enabled: true` alone gives (README: average 20, period 1s, burst 50, the address of the peer)
    plan.require(spec(&["--set", "ingress.rateLimit.enabled=true"]));
    plan.check("rate limit on with no other value: 20 per 1s, burst 50, the peer's address (the documented starting point)", spec(&["--set", "ingress.rateLimit.enabled=true"]), |out| { all_in(out, &["^    average: 20$", r#"^    period: "1s"$"#, "^    burst: 50$", "^        depth: 0$"]) });
    rl_in_namespace(
        plan,
        "rate limit on: the annotation carries the release's namespace",
    );
    // refusals: what Traefik would take but means nothing here, and what cannot work
    plan.refuses(
        "refused: rate limit: average 0 (Traefik reads it as no limit)",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set",
            "ingress.rateLimit.average=0",
        ]),
    );
    plan.refuses(
        "refused: rate limit: average negative",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set",
            "ingress.rateLimit.average=-5",
        ]),
    );
    plan.refuses(
        "refused: rate limit: average not whole",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-json",
            "ingress.rateLimit.average=1.5",
        ]),
    );
    plan.refuses(
        "refused: rate limit: average a string",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.average=20",
        ]),
    );
    plan.refuses(
        "refused: rate limit: average beyond a million",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set",
            "ingress.rateLimit.average=1000001",
        ]),
    );
    plan.refuses(
        "refused: rate limit: burst 0",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set",
            "ingress.rateLimit.burst=0",
        ]),
    );
    plan.refuses(
        "refused: rate limit: burst not whole",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-json",
            "ingress.rateLimit.burst=2.5",
        ]),
    );
    plan.refuses(
        "refused: rate limit: burst null",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-json",
            "ingress.rateLimit.burst=null",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period without a unit",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=1",
        ]),
    );
    plan.refuses("refused: rate limit: period an integer (Traefik would read seconds; the chart wants the unit written)", spec(&["--set", "ingress.rateLimit.enabled=true", "--set", "ingress.rateLimit.period=1"]));
    plan.refuses(
        "refused: rate limit: period in days",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=1d",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period fractional",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=1.5s",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period zero",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=0s",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period zero milliseconds",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=00ms",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period compound",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=1m30s",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period empty",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=",
        ]),
    );
    plan.refuses(
        "refused: rate limit: period negative",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.period=-1s",
        ]),
    );
    plan.refuses(
        "refused: rate limit: depth 6 (more than five proxies is a mistake)",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set",
            "ingress.rateLimit.sourceDepth=6",
        ]),
    );
    plan.refuses(
        "refused: rate limit: depth negative",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set",
            "ingress.rateLimit.sourceDepth=-1",
        ]),
    );
    plan.refuses(
        "refused: rate limit: depth not whole",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-json",
            "ingress.rateLimit.sourceDepth=1.5",
        ]),
    );
    plan.refuses(
        "refused: rate limit: depth a string",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-string",
            "ingress.rateLimit.sourceDepth=1",
        ]),
    );
    plan.refuses("refused: rate limit: enabled with ingress.enabled false (nothing would name the middleware)", spec(&["--set", "ingress.rateLimit.enabled=true", "--set", "ingress.enabled=false"]));
    plan.refuses(
        "refused: rate limit: enabled a string",
        spec(&["--set-string", "ingress.rateLimit.enabled=true"]),
    );
    plan.refuses(
        "refused: rate limit: the deployer's router.middlewares is not a string",
        spec(&[
            "--set",
            "ingress.rateLimit.enabled=true",
            "--set-json",
            r#"ingress.annotations={"traefik.ingress.kubernetes.io/router.middlewares":5}"#,
        ]),
    );
    plan.refuses("refused: rate limit: a wrong number is refused while the limit is off too (found when written, not the day it is turned on)", spec(&["--set", "ingress.rateLimit.average=0"]));
    plan.refuses(
        "refused: rate limit: ... a wrong period, off",
        spec(&["--set-string", "ingress.rateLimit.period=soon"]),
    );
    rl_bounds(
        plan,
        "rate limit: depth 0 and depth 5 are accepted (the bounds)",
    );
    rl_units(plan, "rate limit: the units ms, s, m and h are accepted");
}

const KEY: &str = "traefik.ingress.kubernetes.io/router.middlewares";

fn ingress(render: &str) -> String {
    doc(render, "Ingress", "another-agentic")
}

/// The value of the Ingress's `router.middlewares` annotation (empty if none).
fn rl_annotation(render: &str) -> Result<String> {
    let script = format!("s|^    {KEY}: \\(.*\\)$|\\1|p");
    let printed = tool("sed", &["-n", &script], &[], &ingress(render))?.1;
    Ok(printed.trim_end_matches('\n').to_string())
}

/// The Middleware the render made, by name.
fn rl_name(render: &str) -> Result<String> {
    let printed = tool(
        "sed",
        &["-n", "s/^  name: //p"],
        &[],
        &doc(render, "Middleware", ""),
    )?
    .1;
    Ok(printed.trim_end_matches('\n').to_string())
}

/// The entry the Ingress ought to name for it (the release's namespace is another-agentic-system).
fn rl_ours(render: &str) -> Result<String> {
    Ok(format!(
        "another-agentic-system-{}@kubernetescrd",
        rl_name(render)?
    ))
}

/// The annotation is ours, followed by `rest`.
fn rl_annotation_is(render: &str, rest: &str) -> Result<bool> {
    Ok(rl_annotation(render)? == format!("{}{rest}", rl_ours(render)?))
}

fn rl_names_its_middleware(render: &str) -> Result<bool> {
    Ok(!rl_name(render)?.is_empty() && rl_annotation_is(render, "")?)
}

/// Exactly one `router.middlewares` annotation on the Ingress (the render's comments name the key
/// too, so the Ingress's document is counted).
fn rl_one_annotation(render: &str) -> Result<bool> {
    count(&ingress(render), r"router\.middlewares:", 1)
}

/// The Ingress has one annotation.
fn rl_issuer_alone(render: &str) -> Result<bool> {
    let program = r#"/^  annotations:$/ { a = 1; next } a && /^    / { n++; next } a { exit } END { print n + 0 }"#;
    Ok(awk_out(program, &ingress(render))?.trim() == "1")
}

fn rl_no_namespace(render: &str) -> Result<bool> {
    Ok(!has(&doc(render, "Middleware", ""), "^  namespace:")?)
}

fn rl_deployer_kept_off(plan: &mut Plan, name: &'static str) {
    let set = format!(r#"ingress.annotations={{"{KEY}":"a-b@kubernetescrd"}}"#);
    plan.runs(name, vec![spec(&["--set-json", &set])], |r| {
        let line = format!("    {KEY}: a-b@kubernetescrd");
        Ok(grep(&["-Fqx"], &line, &r[0].out)?.0)
    });
}

/// `grep -v`: any line that is not a Middleware's or an Ingress's passes it. Kept as the shell had it.
fn rl_no_ingress_no_middleware(plan: &mut Plan, name: &'static str) {
    plan.runs(name, vec![spec(&["--set", "ingress.enabled=false"])], |r| {
        Ok(grep(&["-Eqv"], "^kind: (Middleware|Ingress)$", &r[0].out)?.0)
    });
}

fn rl_in_namespace(plan: &mut Plan, name: &'static str) {
    let elsewhere = bare(
        "another-agentic-system",
        "elsewhere",
        &["--set", "ingress.rateLimit.enabled=true"],
    );
    plan.runs(name, vec![elsewhere], |r| {
        let line = format!("{KEY}: elsewhere-another-agentic-ratelimit@kubernetescrd");
        Ok(grep(&["-Fq"], &line, &r[0].out)?.0)
    });
}

/// The limit on with each value of one key renders.
fn rl_all_render(plan: &mut Plan, name: &'static str, flag: &str, key: &str, values: &[&str]) {
    let specs = values
        .iter()
        .map(|v| {
            let set = format!("ingress.rateLimit.{key}={v}");
            spec(&["--set", "ingress.rateLimit.enabled=true", flag, &set])
        })
        .collect();
    plan.runs(name, specs, |r| Ok(r.iter().all(|r| r.ok)));
}

fn rl_bounds(plan: &mut Plan, name: &'static str) {
    rl_all_render(plan, name, "--set", "sourceDepth", &["0", "5"]);
}

fn rl_units(plan: &mut Plan, name: &'static str) {
    let units = ["250ms", "1s", "30s", "2m", "1h"];
    rl_all_render(plan, name, "--set-string", "period", &units);
}
