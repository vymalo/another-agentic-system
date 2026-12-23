//! The model-credential injector and its bridge mode.

use anyhow::Result;

use super::text::{all_in, awk_out, count, doc, golden_is, has, lacks, read};
use super::{Chart, Plan};
use super::{awk, grep, spec};
use crate::chart::golden::Kind;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let injector_values = file("tests/injector.values.yaml");
    let bridge_values = file("tests/injector-bridge.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "injector off by default: no injector object",
        spec(&[]),
        |out| lacks(out, r#"app\.kubernetes\.io/component: injector"#),
    );
    plan.check("injector off by default: the orchestrator's configuration has no server.internal.injector and no token is mounted", spec(&[]), |out| lacks(out, "internal-injector-token"));
    plan.check("injector off by default: no budget read, no ledger route and no x-budget-remaining anywhere", spec(&[]), |out| lacks(out, "x-budget-remaining|budget/v1/remaining|injector-budget|EnvoyExtensionPolicy"));
    plan.check("injector off by default: no Authorino, Agent Router or ext-auth object", spec(&[]), |out| lacks(out, "^kind: (AuthConfig|Authorino|AIGatewayRoute|AIServiceBackend|SecurityPolicy|EnvoyProxy|ClientTrafficPolicy|Gateway)$"));
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: injector.enabled is false by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "false",
                    &awk_out(
                        "/^injector:/{i=1} i && /^  enabled:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &injector_values]));
    plan.check(
        "injector on: Envoy Gateway pins a ClusterIP Service the agents can name",
        spec(&["-f", &injector_values]),
        |out| {
            all_in(
                out,
                &[
                    "^kind: EnvoyProxy$",
                    "^        name: another-agentic-injector-envoy$",
                    "^        type: ClusterIP$",
                ],
            )
        },
    );
    plan.check(
        "injector on: the route selects the model by header and reaches the upstream Backend",
        spec(&["-f", &injector_values]),
        |out| {
            all_in(
                out,
                &[
                    "^              name: x-ai-eg-model$",
                    r#"^              value: "injector-model"$"#,
                    r#"^        hostname: "model.example.invalid"$"#,
                    "^        port: 8080$",
                ],
            )
        },
    );
    plan.check(
        "injector on: the SecurityPolicy is gRPC and scoped to the generated HTTPRoute",
        spec(&["-f", &injector_values]),
        |out| {
            all_in(
                out,
                &[
                    "^      kind: HTTPRoute$",
                    "^      name: another-agentic-injector$",
                    "^  extAuth:$",
                    "^        - name: another-agentic-authorino-authorino-authorization$",
                    "^          port: 50051$",
                ],
            )
        },
    );
    plan.check(
        "injector on: Authorino authenticates the agent pod with a TokenReview",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                "kubernetesTokenReview",
            )
        },
    );
    plan.check(
        "injector on: the TokenReview audiences admit the agents and the orchestrator's own calls",
        spec(&["-f", &injector_values]),
        injector_audiences,
    );
    plan.check("injector on: the orchestrator mounts no projected token for its own model calls (they carry the person's signed prompt)", spec(&["-f", &injector_values]), |out| lacks(out, "model-token|model-injector"));
    plan.check(
        "injector on: the orchestrator's configuration holds no model key",
        spec(&["-f", &injector_values]),
        |out| {
            lacks(
                &doc(out, "ConfigMap", "another-agentic-orchestrator"),
                "apiKey",
            )
        },
    );
    plan.check("injector on: the lease lookup is the broker's run route, keyed by X-Run-Id", spec(&["-f", &injector_values]), |out| has(&doc(out, "AuthConfig", "another-agentic-injector"), r#"url: "http://another-agentic-orchestrator.another-agentic-system.svc:8081/internal/runs/\{request.headers.x-run-id\}/lease""#));
    plan.check(
        "injector on: the lookup presents the injector's own token from a Secret, never a value",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                "name: another-agentic-injector-broker",
            )
        },
    );
    plan.check(
        "injector on: the lease is cached per run, no longer than the lease",
        spec(&["-f", &injector_values]),
        injector_lease_cached,
    );
    plan.check("injector on: Authorization and x-account-id are selectors from the lease, never plain.value or a literal", spec(&["-f", &injector_values]), injector_response_headers);
    plan.check(
        "injector on: a lease without a token is denied, so the gateway never sees an empty Bearer",
        spec(&["-f", &injector_values]),
        injector_lease_required,
    );
    plan.check("injector on: a lease without an account id is denied, so the gateway never sees an empty x-account-id", spec(&["-f", &injector_values]), injector_account_required);
    plan.check(
        "injector on: a request without a run id is denied before any model call",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                "operator: neq",
            )
        },
    );
    plan.check(
        "injector on: the run routes admit Authorino's pods (its operator label)",
        spec(&["-f", &injector_values]),
        |out| {
            all_in(
                out,
                &[r#"^              authorino-resource: "another-agentic-authorino"$"#],
            )
        },
    );
    plan.check(
        "injector on: the broker token is an ExternalSecret property, not a value",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "another-agentic-injector-broker"),
                "property: injector_broker_token",
            )
        },
    );
    plan.check(
        "injector on: no plain.value and no secret-looking value anywhere",
        spec(&["-f", &injector_values]),
        |out| {
            lacks(
                out,
                "sk-[A-Za-z0-9]{8}|ghp_|github_pat_|-----BEGIN|AKIA[0-9A-Z]{16}",
            )
        },
    );
    // The person's balance, read from the ledger at every model call (ANR-669): a read, cached briefly per account, after the
    // lease (it is keyed by the lease's accountId), and a 402 for a spent one, which Authorino cannot produce per rule.
    plan.check("injector on: the budget read is the ledger's route, keyed by the lease's account, its own secret, cached 10 s", spec(&["-f", &injector_values]), injector_budget_read);
    plan.check("injector on: the budget read runs after the lease (its priority group follows the lease's default one)", spec(&["-f", &injector_values]), injector_budget_after_lease);
    plan.check("injector on: a balance the ledger could not answer is denied, so no call spends an unread balance", spec(&["-f", &injector_values]), injector_budget_required);
    plan.check(
        "injector on: the balance reaches the gateway's filter as a selector, never a literal",
        spec(&["-f", &injector_values]),
        injector_budget_header,
    );
    plan.check("injector on: a spent balance is refused with 402 by the Envoy filter on the generated route, and the header removed", spec(&["-f", &injector_values]), injector_402_filter);
    plan.check(
        "injector on: the budget's shared secret is an ExternalSecret property, not a value",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "another-agentic-injector-budget"),
                "property: injector_budget_token",
            )
        },
    );
    plan.check("injector on: the Authorino instance reads only the AuthConfigs that carry its label", spec(&["-f", &injector_values]), |out| has(&doc(out, "Authorino", "another-agentic-authorino"), r#"authConfigLabelSelectors: "agentic.vymalo.com/authorino=another-agentic-authorino""#));
    plan.check(
        "injector on: the AuthConfig carries that label",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                r#"^    agentic.vymalo.com/authorino: "another-agentic-authorino"$"#,
            )
        },
    );
    plan.check(
        "injector on, tokenReview (the default): the account header is x-account-id",
        spec(&["-f", &injector_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                r#"^        "x-account-id":$"#,
            )
        },
    );
    plan.check(
        "injector on, tokenReview (the default): no NetworkPolicy of the injector renders",
        spec(&["-f", &injector_values]),
        |out| lacks(out, "another-agentic-injector-agents"),
    );
    plan.check("injector on: the orchestrator reads the injector's token as server.internal.injector, from a mounted file (without it every lease lookup is a 401)", spec(&["-f", &injector_values]), |out| has(&doc(out, "ConfigMap", "another-agentic-orchestrator"), r#"injector: \{ file: /run/secrets/orchestrator/internal-injector-token \}"#));
    plan.check("injector on: the orchestrator's Secret carries that token from the injector's own AWS property, and the pod mounts it", spec(&["-f", &injector_values]), |out| all_in(out, &["^    - secretKey: internal-injector-token$", "^              - key: internal-injector-token$", "^                path: internal-injector-token$"]));
    plan.check(
        "injector on: the balance check adds no second upstream and no directResponse route",
        spec(&["-f", &injector_values]),
        |out| count(out, "^kind: HTTPRoute$", 0),
    );
    {
        let injector_golden = file("tests/golden/injector.yaml");
        plan.check(
            "injector on: the objects are the golden's, byte for byte",
            spec(&["-f", &injector_values]),
            move |out| golden_is(out, Kind::Injector, &injector_golden),
        );
    }
    plan.refuses(
        "injector: no GatewayClass is required",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "injector.gatewayClassName=",
        ]),
    );
    plan.refuses(
        "injector: no upstream is refused",
        spec(&["-f", &injector_values, "--set", "injector.upstream.url="]),
    );
    plan.refuses(
        "injector: no model is refused",
        spec(&["-f", &injector_values, "--set", "injector.model="]),
    );
    plan.refuses(
        "injector: a cache longer than the 30 s lease is refused",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "injector.broker.cacheTtlSecs=60",
        ]),
    );
    plan.refuses(
        "injector: a token property is required with ExternalSecrets",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "injector.broker.tokenProperty=",
        ]),
    );
    plan.accepts("injector: no ledger URL is allowed since the bridge (ADR 0101, amended 2026-11-30): the model gateway's limiter is the one check", spec(&["-f", &injector_values, "--set", "injector.budget.url="]));
    plan.refuses("injector: a ledger URL with a path, query or credential is refused (the route is appended)", spec(&["-f", &injector_values, "--set", "injector.budget.url=https://ledger.example.invalid:8201/other"]));
    plan.refuses(
        "injector: a ledger URL that is not http or https is refused",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "injector.budget.url=ledger.example.invalid:8201",
        ]),
    );
    plan.refuses(
        "injector: a budget token property is required with ExternalSecrets",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "injector.budget.tokenProperty=",
        ]),
    );
    plan.runs("injector: a balance cache of 0 or above 30 s is refused (a stale one lets a person overspend)", vec![spec(&["-f", &injector_values, "--set", "injector.budget.cacheTtlSecs=0"]), spec(&["-f", &injector_values, "--set", "injector.budget.cacheTtlSecs=31"])], |r| { Ok(!r[0].ok && !r[1].ok) });
    plan.refuses(
        "injector: a broker URL is required without the internal listener",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "orchestrator.internal.enabled=false",
        ]),
    );
    plan.accepts(
        "injector: an explicit broker URL needs no internal listener",
        spec(&[
            "--set",
            "injector.enabled=true",
            "--set",
            "auth.userClaim=sub",
            "--set",
            "injector.gatewayClassName=eg",
            "--set",
            "injector.upstream.url=http://model.example.invalid:8080",
            "--set",
            "injector.model=injector-model",
            "--set",
            "injector.broker.url=http://broker.example.invalid:8081",
            "--set",
            "injector.broker.tokenProperty=injector_broker_token",
            "--set",
            "injector.budget.url=http://ledger.example.invalid:8201",
            "--set",
            "injector.budget.tokenProperty=injector_budget_token",
        ]),
    );
    plan.accepts(
        "injector: ExternalSecrets off needs no token property (the deployment creates the Secret)",
        spec(&[
            "--set",
            "injector.enabled=true",
            "--set",
            "auth.userClaim=sub",
            "--set",
            "injector.gatewayClassName=eg",
            "--set",
            "injector.upstream.url=http://model.example.invalid:8080",
            "--set",
            "injector.model=injector-model",
            "--set",
            "injector.broker.url=http://broker.example.invalid:8081",
            "--set",
            "injector.broker.tokenProperty=",
            "--set",
            "injector.budget.url=http://ledger.example.invalid:8201",
            "--set",
            "injector.budget.tokenProperty=",
            "--set",
            "externalSecrets.enabled=false",
        ]),
    );
    plan.require(spec(&["-f", &bridge_values]));
    plan.check("bridge: no budget lookup, no balance header and no Lua 402 filter anywhere", spec(&["-f", &bridge_values]), |out| lacks(out, r#"^kind: EnvoyExtensionPolicy$|injector-budget|budget/v1/remaining|^        "x-budget-remaining":|"budget-readable""#));
    plan.check(
        "bridge: the AuthConfig asks no token (anonymous)",
        spec(&["-f", &bridge_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                r#"^      anonymous: \{\}$"#,
            )
        },
    );
    plan.check(
        "bridge: no TokenReview anywhere",
        spec(&["-f", &bridge_values]),
        |out| lacks(out, "^      kubernetesTokenReview:$"),
    );
    plan.check(
        "bridge: the account header is the configured one",
        spec(&["-f", &bridge_values]),
        |out| {
            has(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                r#"^        "x-injected-account":$"#,
            )
        },
    );
    plan.check(
        "bridge: x-account-id is not stamped",
        spec(&["-f", &bridge_values]),
        |out| {
            lacks(
                &doc(out, "AuthConfig", "another-agentic-injector"),
                r#"^        "x-account-id":$"#,
            )
        },
    );
    plan.check("bridge: the NetworkPolicy admits the agents' namespace and pods only, on the listener's container port, to the Gateway's proxy pods", spec(&["-f", &bridge_values]), |out| all_in(out, &["^  name: another-agentic-injector-agents$", r#"^  namespace: "envoy-gateway-system"$"#, r#"^              kubernetes.io/metadata.name: "agents"$"#, "^              app.kubernetes.io/part-of: adam$", "^          port: 10080$", r#"^      gateway.envoyproxy.io/owning-gateway-name: "another-agentic-injector"$"#]));
    plan.check("bridge: the lease lookup is still the broker's run route keyed by X-Run-Id, and adam sends nothing else", spec(&["-f", &bridge_values]), |out| has(&doc(out, "AuthConfig", "another-agentic-injector"), r#"internal/runs/\{request.headers.x-run-id\}/lease"#));
    plan.check(
        "bridge: the orchestrator's own model calls do not use a projected token",
        spec(&["-f", &bridge_values]),
        |out| lacks(out, "model-token|model-injector"),
    );
    plan.check(
        "bridge: the orchestrator still reads the injector's token (server.internal.injector)",
        spec(&["-f", &bridge_values]),
        |out| {
            has(
                &doc(out, "ConfigMap", "another-agentic-orchestrator"),
                r#"injector: \{ file: /run/secrets/orchestrator/internal-injector-token \}"#,
            )
        },
    );
    {
        let injector_bridge_golden = file("tests/golden/injector-bridge.yaml");
        plan.check(
            "bridge: the objects are the golden's, byte for byte",
            spec(&["-f", &bridge_values]),
            move |out| golden_is(out, Kind::Injector, &injector_bridge_golden),
        );
    }
    plan.refused_says(
        "injector.agentIdentity.anonymous.namespace is required",
        "the anonymous mode without an agents' namespace (an empty selector admits every pod)",
        spec(&[
            "-f",
            &bridge_values,
            "--set",
            "injector.agentIdentity.anonymous.namespace=",
        ]),
    );
    plan.refused_says(
        "injector.agentIdentity.anonymous.namespace is required",
        "the anonymous mode with an invalid namespace",
        spec(&[
            "-f",
            &bridge_values,
            "--set",
            "injector.agentIdentity.anonymous.namespace=Not_A_Name",
        ]),
    );
    plan.refused_says(
        "injector.agentIdentity.anonymous.matchLabels must be a map",
        "the anonymous mode with pod labels that are a list",
        spec(&[
            "-f",
            &bridge_values,
            "--set-json",
            r#"injector.agentIdentity.anonymous.matchLabels=["a"]"#,
        ]),
    );
    plan.refused_says(
        "injector.agentIdentity.mode must be tokenReview or anonymous",
        "an agent identity mode that is neither",
        spec(&[
            "-f",
            &bridge_values,
            "--set",
            "injector.agentIdentity.mode=none",
        ]),
    );
    plan.refused_says(
        "injector.accountHeader must be a lower-case HTTP header name",
        "an account header with upper case",
        spec(&[
            "-f",
            &bridge_values,
            "--set",
            "injector.accountHeader=X-Account",
        ]),
    );
    plan.refused_says(
        "injector.accountHeader must not be",
        "an account header that is Authorization",
        spec(&[
            "-f",
            &bridge_values,
            "--set",
            "injector.accountHeader=authorization",
        ]),
    );
    plan.refused_says(
        "injector.envoyNamespace must be a namespace name",
        "the anonymous mode with a bad Envoy namespace",
        spec(&[
            "-f",
            &bridge_values,
            "--set",
            "injector.envoyNamespace=Bad_NS",
        ]),
    );
    plan.runs("bridge: a budget URL turns the balance read back on, with the filter and the ledger secret", vec![spec(&["-f", &bridge_values, "--set", "injector.budget.url=http://ledger.example.invalid:8201", "--set", "injector.budget.tokenProperty=injector_budget_token"])], |r| { has(&r[0].out, "kind: EnvoyExtensionPolicy") });
    plan.refuses(
        "bridge: the TokenReview mode with a bad account header is refused too",
        spec(&[
            "-f",
            &injector_values,
            "--set",
            "injector.accountHeader=Bad_Header",
        ]),
    );
    plan.require(spec(&[]));
}

/// The TokenReview's audiences name the agents and the orchestrator's own calls.
fn injector_audiences(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
    /^      kubernetesTokenReview:$/ { k = 1 }
    k && /^        audiences:$/ { a = 1 }
    a && /^          - another-agentic-injector$/ { agents = 1 }
    a && /^          - another-agentic-orchestrator$/ { orchestrator = 1 }
    END { exit !(a && agents && orchestrator) }"#,
        object,
    )?
    .0)
}

/// The lease is cached per run, for 30 seconds.
fn injector_lease_cached(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    all_in(
        object,
        &[
            "^          selector: request.headers.x-run-id$",
            "^        ttl: 30$",
        ],
    )
}

/// `Authorization` and `x-account-id` are selectors from the lease, never a literal.
fn injector_response_headers(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
    /^  response:$/ { res = 1 }
    res && /selector: "Bearer \{auth.metadata.lease.token\}"/ { token = 1 }
    res && /selector: "\{auth.metadata.lease.accountId\}"/ { account = 1 }
    res && (/plain.value:/ || /^            value:/) { bad = 1 }
    END { exit !(token && account && !bad) }"#,
        object,
    )?
    .0)
}

/// A lease without a token is denied.
fn injector_lease_required(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
    /^  authorization:$/ { a = 1 }
    /^  response:$/ { a = 0 }
    a && index($0, "selector: auth.metadata.lease.token") { lease = 1 }
    a && lease && /operator: neq/ { ok = 1; lease = 0 }
    END { exit !ok }"#,
        object,
    )?
    .0)
}

/// A lease without an account id is denied.
fn injector_account_required(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
    /^  authorization:$/ { a = 1 }
    /^  response:$/ { a = 0 }
    a && index($0, "selector: auth.metadata.lease.accountId") { seen = 1 }
    a && seen && /operator: neq/ { ok = 1; seen = 0 }
    END { exit !ok }"#,
        object,
    )?
    .0)
}

/// The budget read: the ledger's route, keyed by the lease's account, its own secret, cached.
fn injector_budget_read(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(all_in(
        object,
        &[
            r#"^    "budget":$"#,
            "^      priority: 1$",
            r#"^        url: "http://ledger.example.invalid:8201/budget/v1/remaining\?account_id=\{auth.metadata.lease.accountId\}"$"#,
            "^          selector: auth.metadata.lease.accountId$",
            "^        ttl: 10$",
        ],
    )? && awk(
        r#"
      /^    "budget":$/ { b = 1 }
      b && /^          name: another-agentic-injector-budget$/ { n = 1 }
      b && /^          key: token$/ { k = 1 }
      END { exit !(n && k) }"#,
        object,
    )?
    .0)
}

/// The budget read's priority group follows the lease's.
fn injector_budget_after_lease(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
      /^        ttl: 30$/ { lease = NR }
      /^      priority: 1$/ { budget = NR }
      END { exit !(lease && budget && lease < budget) }"#,
        object,
    )?
    .0)
}

/// A balance the ledger did not answer is denied.
fn injector_budget_required(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
    /^  authorization:$/ { a = 1 }
    /^  response:$/ { a = 0 }
    a && index($0, "selector: auth.metadata.budget.remaining_micros") { seen = 1 }
    a && seen && /operator: neq/ { ok = 1; seen = 0 }
    END { exit !ok }"#,
        object,
    )?
    .0)
}

/// The balance reaches the filter as a selector.
fn injector_budget_header(render: &str) -> Result<bool> {
    let object = &doc(render, "AuthConfig", "another-agentic-injector");
    Ok(awk(
        r#"
      /^  response:$/ { r = 1 }
      r && /^        "x-budget-remaining":$/ { h = 1 }
      h && /selector: "\{auth.metadata.budget.remaining_micros\}"$/ { s = 1 }
      END { exit !(h && s) }"#,
        object,
    )?
    .0)
}

/// A spent balance is refused with 402 by the Lua filter, and the header removed.
fn injector_402_filter(render: &str) -> Result<bool> {
    let object = &doc(
        render,
        "EnvoyExtensionPolicy",
        "another-agentic-injector-balance",
    );
    all_in(
        object,
        &[
            "^      name: another-agentic-injector$",
            "^kind: EnvoyExtensionPolicy$",
            "^    - type: Inline$",
            r#"\[":status"\] = "402""#,
            r#""error":"model_locked""#,
            r#"headers:remove\("x-budget-remaining"\)"#,
        ],
    )
}
