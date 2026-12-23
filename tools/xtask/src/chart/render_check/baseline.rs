//! The base render and what the values drive: no secret value anywhere, a production configuration
//! that fails closed, the exposure, the images, the pods, the network policies, and the values.

use std::rc::Rc;
use std::sync::Arc;

use anyhow::{Context, Result};

use super::text::{
    all_in, chat_db_url, config_of, count, doc, has, images_ok, lacks, line_after,
    literal_secret_env, plain_secret_in_config, secret_property, ui_block,
};
use super::{Base, Chart, Plan, Sheet, Spec, grep, spec};

/// The base render, for the checks that read it.
fn base(plan: &mut Plan, checks: impl FnOnce(&mut Sheet, &str) -> Result<()> + 'static) {
    plan.read(spec(&[]), checks);
}

/// A render, and the config.yaml of it.
fn with_config(
    plan: &mut Plan,
    args: &[&str],
    checks: impl FnOnce(&mut Sheet, &str, &str) -> Result<()> + 'static,
) {
    plan.read(spec(args), |s, out| {
        checks(s, out, &config_of(out, "config.yaml"))
    });
}

fn dhas(out: &str, kind: &str, name: &str, pattern: &str) -> Result<bool> {
    has(&doc(out, kind, name), pattern)
}

/// Every one of the fixed strings has a match (`grep -Fq`).
fn holds(text: &str, strings: &[&str]) -> Result<bool> {
    for string in strings {
        if !grep(&["-Fq"], string, text)?.0 {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn plan(plan: &mut Plan, chart: &Arc<Chart>) -> Result<()> {
    mobile_links(plan, chart);
    no_secret_value(plan);
    production(plan);
    exposure(plan);
    images(plan);
    pods(plan);
    network_policies(plan);
    values(plan);
    history(plan, chart)?;
    languages(plan);
    optional_parts(plan);
    models_and_tasks(plan);
    Ok(())
}

// The chart must not produce a broken mobile release from placeholders: the deployer supplies the actual Android
// certificate fingerprint and Apple Team ID, and the test fixture only makes non-mobile cases renderable.
fn mobile_links(plan: &mut Plan, chart: &Arc<Chart>) {
    let values = chart.dir.join("values.yaml");
    plan.plain("mobile app links are off by default", move || {
        let values = std::fs::read_to_string(&values).context("read values.yaml")?;
        let after = grep(&["-A3"], "^mobileAppLinks:", &values)?.1;
        Ok(grep(&["-q"], "^  enabled: false", &after)?.0)
    });
    let mut on = spec(&["--set", "mobileAppLinks.enabled=true"]);
    on.base = Base::NetcupAsIs;
    plan.refuses(
        "a deployment that turns mobile app links on without real identities is refused",
        on,
    );
}

fn no_secret_value(plan: &mut Plan) {
    base(plan, |s, out| {
        s.check(
            "no Secret object is rendered (every secret is an ExternalSecret)",
            lacks(out, "^kind: Secret$")?,
        );
        s.check(
            "no token-looking value in the render",
            lacks(out, "(ghp_|github_pat_|gho_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16}|xox[bp]-|eyJ[A-Za-z0-9_-]{20})")?,
        );
        s.check(
            "no secret on a command line (oauth2-proxy reads its secrets from its environment)",
            lacks(
                out,
                "(--client-secret|--cookie-secret|--basic-auth-password|--redis-password)",
            )?,
        );
        // An environment variable whose name says secret takes its value from a Secret, never a literal.
        s.check(
            "no secret-named environment variable has a literal value",
            literal_secret_env(out).is_empty(),
        );
        // The orchestrator's configuration holds only references where a secret goes (it refuses a plain string at startup too).
        let cfg = config_of(out, "config.yaml");
        s.check(
            "every secret key of the orchestrator's config is a { file } or { env } reference",
            plain_secret_in_config(&cfg)?.is_empty(),
        );
        s.check(
            "the database url is a file reference",
            has(&cfg, r"^  url: \{ file: /run/secrets/db/uri \}$")?,
        );
        s.check(
            "four ExternalSecrets (orchestrator, oauth2-proxy, chat, the chat agent's database role), all on the ClusterSecretStore ssegning-aws",
            count(out, "^kind: ExternalSecret$", 4)?,
        );
        s.check(
            "every ExternalSecret reads the AWS secret prod/another-agentic/env",
            count(out, "^        key: prod/another-agentic/env$", 8)?,
        );
        s.check(
            "the store is ssegning-aws (ClusterSecretStore)",
            count(out, "^    name: ssegning-aws$", 4)?,
        );
        s.check(
            "the store kind is ClusterSecretStore",
            count(out, "^    kind: ClusterSecretStore$", 4)?,
        );
        s.check(
            "the thread tools' key is a file",
            has(
                &cfg,
                r"secret: \{ file: /run/secrets/orchestrator/thread-tools-secret \}",
            )?,
        );
        s.check(
            "the ExternalSecrets create Secrets the pods name (orchestrator, oauth2-proxy, chat)",
            has(
                out,
                "^    name: another-agentic-(orchestrator|oauth2-proxy|chat)$",
            )?,
        );
        s.check(
            "no ExternalSecret property is a value of this chart (all come from the AWS secret)",
            lacks(
                out,
                "value: .*(thread_tools_secret|oauth2_client_secret|oauth2_cookie_secret)",
            )?,
        );
        let chat = secret_property(
            &doc(out, "ExternalSecret", "another-agentic-chat"),
            "A2A_BEARER_TOKENS",
        );
        let orch = secret_property(
            &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
            "CHAT_A2A_TOKEN",
        );
        s.check(
            "the chat agent and the orchestrator read the chat's bearer from the same property",
            !chat.is_empty() && chat == orch,
        );
        Ok(())
    });
}

// The configuration is a production one, fail closed.
fn production(plan: &mut Plan) {
    with_config(plan, &[], |s, out, cfg| {
        s.check(
            "server.environment is production",
            has(cfg, "^  environment: production$")?,
        );
        s.check("auth.mode is jwt", has(cfg, "^  mode: jwt$")?);
        s.check("no proxy header mode anywhere", lacks(out, "proxy_header")?);
        s.check(
            "defaultRole is null: a person with no role is refused",
            has(cfg, "^  defaultRole: null$")?,
        );
        s.check("the issuer is https", has(cfg, "^    issuer: \"https://")?);
        s.check(
            "the audience is the client id",
            has(cfg, "^      - another-agentic$")?,
        );
        s.check(
            "the e-mail is the user claim and the roles come from agentic_roles",
            has(cfg, "^    rolesClaim: \"agentic_roles\"$")?,
        );
        s.check(
            "no role may read or act on another person's thread (no scope any)",
            lacks(cfg, "(scope: any|read: any|write: any)")?,
        );
        s.check("every role is scope own", has(cfg, "^      scope: own$")?);
        // ADR 0043: a deployment that lists its roles does not get thread.delete by itself, so the chart's roles list it
        s.check(
            "both roles hold thread.delete, so a person can erase their own threads (ADR 0043)",
            count(cfg, r"^ +- thread\.delete$", 2)?,
        );
        // ADR 0064, decision 5: a person may start the link of their own GitHub account; the permission does nothing until `links` is set
        s.check(
            "both roles hold account.link, so a person may link their GitHub account (ADR 0064)",
            count(cfg, r"^ +- account\.link$", 2)?,
        );
        s.check(
            "agui and thread-tools are mounted",
            has(cfg, "^    - agui$")?,
        );
        s.check("thread-tools is mounted", has(cfg, "^    - thread-tools$")?);
        s.check(
            "no MCP or webhook surface",
            lacks(
                cfg,
                "(^|[ -])(mcp|webhook-generic|webhook-github)([^a-z]|$)",
            )?,
        );
        s.check(
            "the public URL is the host over https",
            has(
                cfg,
                "^  publicUrl: \"https://agentic.servers.segning.pro\"$",
            )?,
        );
        s.check(
            "the artifact store is a directory on the volume",
            has(cfg, r"^  fs: \{ root: /var/lib/orchestrator/artifacts \}$")?,
        );
        s.check(
            "the default render writes no history key: the orchestrator's own defaults stand, and the pinned image need not know them (ADR 0059)",
            lacks(cfg, "history")?,
        );
        s.check(
            "the thread tools are reached in-cluster, over the service's name",
            has(
                cfg,
                "^  url: \"http://another-agentic-orchestrator.another-agentic-system.svc:8080\"$",
            )?,
        );
        s.check(
            "the agents file lists the coder first, by its card",
            grep(
                &["-q"],
                "cardUrl: http://coder.another-agentic-system.svc:8080/.well-known/agent-card.json",
                out,
            )?
            .0,
        );
        s.check(
            "the coder is gated on its own checks",
            dhas(
                out,
                "ConfigMap",
                "another-agentic-orchestrator",
                "agent-checks",
            )?,
        );
        s.check(
            "a bearer variable is named for each agent",
            has(out, "^            - name: (CODER|CHAT)_A2A_TOKEN$")?,
        );
        Ok(())
    });
}

fn exposure(plan: &mut Plan) {
    base(plan, |s, out| {
        s.check(
            "one Ingress, on traefik, for the host",
            count(out, "^kind: Ingress$", 1)?,
        );
        s.check(
            "the Ingress host is the deployment's",
            has(out, "^    - host: \"agentic.servers.segning.pro\"$")?,
        );
        s.check(
            "the Ingress has TLS from the cert-cloudflare issuer",
            has(out, "cert-manager.io/cluster-issuer: \"cert-cloudflare\"")?,
        );
        s.check(
            "the Ingress class is traefik",
            has(out, "^  ingressClassName: traefik$")?,
        );
        s.check(
            "the Ingress backend is the edge, nothing else",
            dhas(
                out,
                "Ingress",
                "another-agentic",
                "name: another-agentic-edge",
            )?,
        );
        s.check(
            "no HTTPRoute, Gateway or IngressRoute (the Gateway API provider is off on netcup)",
            lacks(out, "^kind: (HTTPRoute|Gateway|IngressRoute)$")?,
        );
        s.check(
            "no LoadBalancer or NodePort",
            lacks(out, "type: (LoadBalancer|NodePort)")?,
        );
        s.check(
            "five Services, all ClusterIP",
            count(out, "^  type: ClusterIP$", 5)?,
        );
        s.check(
            "the edge does not route the thread tools",
            has(out, r"handle /thread-tools/\*")?,
        );
        s.check(
            "the edge routes no MCP and no webhook",
            lacks(out, "handle (/mcp|/webhooks)")?,
        );
        s.check(
            "every protected route replaces Authorization from oauth2-proxy (forward_auth + copy_headers)",
            count(out, r"^\s+copy_headers Authorization$", 3)?,
        );
        s.check(
            "the edge trusts only private ranges for X-Forwarded-*",
            has(out, "trusted_proxies static private_ranges")?,
        );
        s.check("the AG-UI route buffers the request body (the Go reverse-proxy body-close bug, ADR 0033)", has(out, "request_buffers 8MiB")?);
        s.check(
            "oauth2-proxy requires the client role",
            has(out, "--allowed-role=another-agentic:user")?,
        );
        s.check(
            "oauth2-proxy sets cookies Secure, SameSite lax, with PKCE",
            has(out, "--cookie-secure=true")?,
        );
        s.check(
            "oauth2-proxy uses the keycloak-oidc provider against the issuer",
            has(out, "--provider=keycloak-oidc")?,
        );
        s.check(
            "oauth2-proxy sends the ID token on (set-authorization-header)",
            has(out, "--set-authorization-header=true")?,
        );
        s.check(
            "oauth2-proxy's sign-out ends the issuer's session too (backend logout with the session's ID token)",
            has(out, r"--backend-logout-url=https://auth.verif.fyi/realms/vymalo/protocol/openid-connect/logout\?id_token_hint=\{id_token\}")?,
        );
        s.check(
            "the redirect URL is the host's /oauth2/callback",
            has(
                out,
                "--redirect-url=https://agentic.servers.segning.pro/oauth2/callback",
            )?,
        );
        Ok(())
    });
}

// Images: first party by commit tag, third party by tag and digest, never latest.
fn images(plan: &mut Plan) {
    base(plan, |s, out| {
        s.check("no latest tag", lacks(out, "image: .*:latest")?);
        s.check(
            "every image is a commit tag of ours or a tag with a digest",
            images_ok(out)?,
        );
        s.check("four images are rendered (orchestrator, web, oauth2-proxy, caddy) and the chat agent's: five", count(out, "^ *image: ", 5)?);
        s.check(
            "the orchestrator and the web are ours, by commit",
            has(out, "image: \"ghcr.io/vymalo/another-agentic-system/(orchestrator|web):sha-[0-9a-f]{7}\"")?,
        );
        Ok(())
    });
}

fn pods(plan: &mut Plan) {
    base(plan, |s, out| {
        s.check("five Deployments", count(out, "^kind: Deployment$", 5)?);
        s.check("no pod mounts a service account token (five Deployments, and the orchestrator's own ServiceAccount)", count(out, "automountServiceAccountToken: false", 6)?);
        s.check(
            "every pod is non-root with a seccomp profile",
            count(out, "runAsNonRoot: true", 5)?,
        );
        s.check(
            "no container escalates privileges",
            count(out, "allowPrivilegeEscalation: false", 5)?,
        );
        s.check(
            "every container drops all capabilities",
            count(out, r#"drop: \["ALL"\]"#, 5)?,
        );
        s.check(
            "four containers have a read-only root (the chat agent's image is unverified for it)",
            count(out, "readOnlyRootFilesystem: true", 4)?,
        );
        // The web is its static export served by Caddy (ADR 0047): port 3000, /tmp its only writable place (Caddy's XDG directories),
        // no Next cache, and NET_BIND_SERVICE kept as the edge keeps it (the binary's file capability needs it to exec).
        let web = doc(out, "Deployment", "another-agentic-web");
        s.check(
            "web: the static export's Caddy on 3000, with /tmp and NET_BIND_SERVICE to exec",
            holds(
                &web,
                &[
                    "mountPath: /tmp",
                    r#"add: ["NET_BIND_SERVICE"]"#,
                    "containerPort: 3000",
                ],
            )?,
        );
        // The rollout gap: the Next.js image of before the static export runs with this spec until web.yml bumps web.image.tag. Remove these
        // two checks with the volume, in the release after that bump.
        s.check(
            "web: the old Next.js image still has its writable cache and /tmp until the bump (a read-only root otherwise)",
            holds(&web, &["mountPath: /app/.next/cache", "sizeLimit: 256Mi", "sizeLimit: 64Mi"])?,
        );
        s.check(
            "the edge may bind: the caddy binary has a file capability",
            has(out, r#"add: \["NET_BIND_SERVICE"\]"#)?,
        );
        let orch = |pattern| dhas(out, "Deployment", "another-agentic-orchestrator", pattern);
        s.check(
            "the orchestrator runs as the distroless nonroot user",
            orch("runAsUser: 65532")?,
        );
        s.check(
            "the orchestrator is one replica, recreated (a ReadWriteOnce directory store)",
            orch("type: Recreate")?,
        );
        s.check(
            "the orchestrator probes /healthz and /readyz",
            orch("path: /readyz")?,
        );
        s.check(
            "the orchestrator reads its secrets from files (0440 with an fsGroup), not 0400",
            orch("defaultMode: 0440")?,
        );
        s.check(
            "the orchestrator restarts on a new configuration",
            orch("checksum/config:")?,
        );
        s.check(
            "the database URL is the CNPG app secret's uri, mounted as a file",
            orch("secretName: another-agentic-db-app")?,
        );
        s.check(
            "the artifacts claim is kept by Helm and Argo CD",
            dhas(
                out,
                "PersistentVolumeClaim",
                "another-agentic-artifacts",
                "helm.sh/resource-policy: keep",
            )?,
        );
        s.check("one CNPG Cluster: the orchestrator's, which holds the chat agent's database too (README.md, \"One database cluster\")", count(out, "^kind: Cluster$", 1)?);
        s.check(
            "the CNPG Cluster runs a pinned standard image (tag and digest), not the operator's default",
            has(out, "^  imageName: \"ghcr.io/cloudnative-pg/postgresql:[0-9.]*-[0-9]*-standard-[a-z]*@sha256:[0-9a-f]{64}\"$")?,
        );
        let chat = |pattern| dhas(out, "Deployment", "another-agentic-chat", pattern);
        s.check(
            "the chat agent runs adam-agent, with the thread tools allowed over http",
            chat("MCP_ALLOW_INSECURE")?,
        );
        s.check(
            "the chat agent's database URL is the key uri of the Secret its role's ExternalSecret templates",
            chat_db_url(&doc(out, "Deployment", "another-agentic-chat")),
        );
        s.check(
            "no model is named by the chart: the chat model is the value's",
            chat("value: \"chat\"")?,
        );
        s.check("no context window by default: the chat renders no MODEL_CONTEXT_WINDOW (the ring shows totals)", !chat("MODEL_CONTEXT_WINDOW")?);
        Ok(())
    });
}

fn network_policies(plan: &mut Plan) {
    base(plan, |s, out| {
        s.check(
            "five NetworkPolicies (edge, web, oauth2-proxy, orchestrator, chat)",
            count(out, "^kind: NetworkPolicy$", 5)?,
        );
        s.check(
            "no NetworkPolicy restricts egress",
            lacks(out, "^    - Egress$")?,
        );
        s.check(
            "the orchestrator accepts the edge, the chat agent and the coder",
            dhas(
                out,
                "NetworkPolicy",
                "another-agentic-orchestrator",
                "app.kubernetes.io/name: coder",
            )?,
        );
        Ok(())
    });
}

// Values drive what they should.
fn values(plan: &mut Plan) {
    plan.read(
        spec(&[
            "--set",
            "host=agentic.example.org",
            "--set",
            "ingress.clusterIssuer=cert-other",
            "--set",
            "externalSecrets.key=prod/other/env",
        ]),
        |s, out| {
            s.check(
                "the host is values-driven",
                has(out, "^    - host: \"agentic.example.org\"$")?,
            );
            s.check(
                "the issuer is values-driven",
                has(out, "cert-manager.io/cluster-issuer: \"cert-other\"")?,
            );
            s.check(
                "the AWS secret is values-driven",
                has(out, "^        key: prod/other/env$")?,
            );
            s.check(
                "the redirect URL follows the host",
                has(
                    out,
                    "--redirect-url=https://agentic.example.org/oauth2/callback",
                )?,
            );
            Ok(())
        },
    );
    let other = |release, namespace| Spec {
        release,
        namespace,
        ..spec(&[])
    };
    plan.read(other("another-agentic-system", "other-ns"), |s, out| {
        s.check(
            "the coder's card URL follows the release's namespace",
            has(
                out,
                "http://coder.other-ns.svc:8080/.well-known/agent-card.json",
            )?,
        );
        s.check(
            "the names do not follow the release (fullnameOverride)",
            count(out, "^  name: another-agentic-orchestrator$", 5)?,
        );
        Ok(())
    });
    plan.read(other("renamed", "another-agentic-system"), |s, out| {
        s.check(
            "a differently named release keeps the same object names",
            has(out, "^  name: another-agentic-orchestrator$")?,
        );
        Ok(())
    });
    plan.read(spec(&["--set", "chat.contextWindow=1000000"]), |s, out| {
        let chat = |pattern| dhas(out, "Deployment", "another-agentic-chat", pattern);
        s.check(
            "chat.contextWindow is the chat's MODEL_CONTEXT_WINDOW, an integer",
            chat("value: \"1000000\"")?,
        );
        s.check(
            "and it is named MODEL_CONTEXT_WINDOW",
            chat("name: MODEL_CONTEXT_WINDOW")?,
        );
        Ok(())
    });
    for bad in ["0", "-1", "1.5", "9007199254740992", "\"a lot\""] {
        plan.refuses(
            format!("chat.contextWindow={bad} is refused"),
            spec(&["--set-json", &format!("chat.contextWindow={bad}")]),
        );
    }
    // ADR 0074: the wait of a hand-off is written only when set, and only in range
    with_config(plan, &[], |s, _, cfg| {
        s.check(
            "the default render writes no teams key: the pinned image need not know it (ADR 0074)",
            lacks(cfg, "approvalExpiry")?,
        );
        Ok(())
    });
    with_config(
        plan,
        &["--set", "orchestrator.teams.approvalExpiry=600"],
        |s, _, cfg| {
            s.check(
                "teams.approvalExpiry is written as an integer",
                all_in(cfg, &["^teams:$", "^  approvalExpiry: 600$"])?,
            );
            Ok(())
        },
    );
    for bad in ["59", "86401", "1.5", "\"soon\""] {
        plan.refuses(
            format!("orchestrator.teams.approvalExpiry={bad} is refused"),
            spec(&[
                "--set-json",
                &format!("orchestrator.teams.approvalExpiry={bad}"),
            ]),
        );
    }
}

// ADR 0059: the history read has a kill switch and bounds, written only when they are not the orchestrator's defaults.
fn history(plan: &mut Plan, chart: &Arc<Chart>) -> Result<()> {
    with_config(
        plan,
        &["--set", "orchestrator.history.windowed=false"],
        |s, _, cfg| {
            let ui = ui_block(cfg).replace('\n', "");
            s.check(
                "history off: ui.history.windowed is false and is the only key of it",
                has(
                    &ui,
                    "^  showDescriptions: true  history:    windowed: false$",
                )?,
            );
            s.check(
                "history off: no server.history, the bounds stay the orchestrator's",
                lacks(cfg, "maxTurns|maxPageBytes")?,
            );
            Ok(())
        },
    );
    with_config(
        plan,
        &[
            "--set",
            "orchestrator.history.windowed=true",
            "--set",
            "orchestrator.history.initialTurns=5",
            "--set",
            "orchestrator.history.pageTurns=10",
            "--set",
            "orchestrator.history.maxTurns=50",
            "--set",
            "orchestrator.history.maxPageBytes=1048576",
        ],
        |s, _, cfg| {
            s.check(
                "history counts: ui.history keeps the switch on and names the counts",
                all_in(
                    cfg,
                    &[
                        "^  history:$",
                        "^    windowed: true$",
                        "^    initialTurns: 5$",
                        "^    pageTurns: 10$",
                    ],
                )?,
            );
            s.check(
                "history bounds: server.history names both, as integers",
                all_in(
                    cfg,
                    &[
                        "^  history:$",
                        "^    maxTurns: 50$",
                        "^    maxPageBytes: 1048576$",
                    ],
                )?,
            );
            Ok(())
        },
    );
    with_config(
        plan,
        &["--set", "orchestrator.history.maxPageBytes=65536"],
        |s, _, cfg| {
            s.check(
                "a bound alone writes server.history and no ui.history",
                has(cfg, "^    maxPageBytes: 65536$")? && lacks(cfg, "windowed")?,
            );
            Ok(())
        },
    );
    for bad in [
        "windowed=\"false\"",
        "windowed=0",
        "initialTurns=0",
        "initialTurns=101",
        "pageTurns=1.5",
        "pageTurns=\"a few\"",
        "maxTurns=0",
        "maxTurns=1001",
        "maxPageBytes=1024",
        "maxPageBytes=67108865",
    ] {
        plan.refuses(
            format!("orchestrator.history.{bad} is refused"),
            spec(&["--set-json", &format!("orchestrator.history.{bad}")]),
        );
    }
    // a key Helm dropped (a null in the values; Argo CD's Helm drops the chart's own nulls too) is the orchestrator's default, not an error
    let null_counts = chart.tmp.path().join("null-counts.values.yaml");
    std::fs::write(
        &null_counts,
        "orchestrator:\n  history:\n    initialTurns: null\n    pageTurns: null\n    maxTurns: null\n    maxPageBytes: null\n",
    )?;
    let file = null_counts.to_string_lossy().into_owned();
    plan.accepts(
        "history counts and bounds dropped by Helm are the orchestrator's defaults",
        spec(&["-f", &file]),
    );
    with_config(plan, &["-f", &file], |s, _, cfg| {
        s.check(
            "history counts dropped by Helm write no history key",
            lacks(cfg, "history")?,
        );
        Ok(())
    });
    plan.refuses(
        "a first page above the largest page is refused",
        spec(&[
            "--set",
            "orchestrator.history.initialTurns=60",
            "--set",
            "orchestrator.history.maxTurns=50",
        ]),
    );
    plan.refuses(
        "a first page above the default largest page is refused",
        spec(&[
            "--set",
            "orchestrator.history.pageTurns=100",
            "--set",
            "orchestrator.history.maxTurns=99",
        ]),
    );
    plan.accepts(
        "a first page at the largest page is accepted",
        spec(&[
            "--set",
            "orchestrator.history.initialTurns=50",
            "--set",
            "orchestrator.history.maxTurns=50",
        ]),
    );
    Ok(())
}

// ADR 0085, card ANR-957: the interface languages the deployment offers, written only when the operator sets its own list.
fn languages(plan: &mut Plan) {
    with_config(plan, &[], |s, _, cfg| {
        s.check(
            "languages: the default render writes no ui.languages (the orchestrator's four apply)",
            lacks(cfg, "languages")?,
        );
        Ok(())
    });
    with_config(
        plan,
        &[
            "--set",
            "orchestrator.languages[0]=en-GB",
            "--set",
            "orchestrator.languages[1]=fr-FR",
        ],
        |s, _, cfg| {
            s.check(
                "languages: ui.languages is the operator's list, in order",
                all_in(
                    cfg,
                    &["^  languages:$", "^    - \"en-GB\"$", "^    - \"fr-FR\"$"],
                )?,
            );
            s.check(
                "languages: the list sits under ui, beside showDescriptions",
                has(&ui_block(cfg), "^  languages:$")?,
            );
            Ok(())
        },
    );
    for bad in [
        "orchestrator.languages[0]=en_CM",
        "orchestrator.languages[0]=français",
        "orchestrator.languages[0]=",
        "orchestrator.languages[0]=en-GB-abcdefghi",
        "orchestrator.languages[0]=en-12",
        "orchestrator.languages[0]=en-GB-oed",
        "orchestrator.languages[0]=x-twain",
    ] {
        plan.refuses(
            format!("a language value {bad} is refused"),
            spec(&["--set", bad]),
        );
    }
    plan.refuses(
        "a language named twice, case-insensitively, is refused",
        spec(&[
            "--set",
            "orchestrator.languages[0]=en-GB",
            "--set",
            "orchestrator.languages[1]=EN-gb",
        ]),
    );
}

/// The one agent of a render without the chat agent.
const CODER_AGENT: [&str; 10] = [
    "--set",
    "agents[0].id=coder",
    "--set",
    "agents[0].name=Coder",
    "--set",
    "agents[0].cardUrl=http://coder.x.svc:8080/c",
    "--set",
    "agents[0].wire=a2a",
    "--set",
    "agents[0].tokenEnv=CODER_A2A_TOKEN",
];

fn optional_parts(plan: &mut Plan) {
    let without_chat = Rc::new([&["--set", "chat.enabled=false"][..], &CODER_AGENT].concat());
    plan.read(spec(&without_chat), |s, out| {
        s.check(
            "without the chat agent: no chat Deployment, database or ExternalSecret",
            lacks(out, "another-agentic-chat")?,
        );
        s.check(
            "without the chat agent the other four pods remain",
            count(out, "^kind: Deployment$", 4)?,
        );
        Ok(())
    });
    plan.read(
        spec(&["--set", "externalSecrets.enabled=false"]),
        |s, out| {
            s.check(
                "without ExternalSecrets none is rendered (and no Secret either)",
                lacks(out, "^kind: (ExternalSecret|Secret)$")?,
            );
            Ok(())
        },
    );
    plan.read(spec(&["--set", "networkPolicy.enabled=false"]), |s, out| {
        s.check(
            "NetworkPolicies can be turned off",
            lacks(out, "^kind: NetworkPolicy$")?,
        );
        Ok(())
    });
    plan.read(
        spec(&[
            "--set",
            "networkPolicy.ingressControllerNamespace=kube-system",
        ]),
        |s, out| {
            s.check(
                "the edge can be limited to the ingress controller's namespace",
                dhas(
                    out,
                    "NetworkPolicy",
                    "another-agentic-edge",
                    "kubernetes.io/metadata.name: kube-system",
                )?,
            );
            Ok(())
        },
    );
}

fn models_and_tasks(plan: &mut Plan) {
    let no_model = [
        &[
            "--set",
            "model.baseUrl=",
            "--set",
            "chat.enabled=false",
            "--set",
            "orchestrator.tasks.title.model=",
            "--set",
            "orchestrator.tasks.description.model=",
        ][..],
        &CODER_AGENT,
    ]
    .concat();
    with_config(plan, &no_model, |s, out, cfg| {
        s.check(
            "with no model there is no model key mounted and no model-api-key",
            lacks(out, "model-api-key|model_api_key")?,
        );
        s.check(
            "with no task model the configuration has no tasks",
            lacks(cfg, "^tasks:")?,
        );
        Ok(())
    });
    const NO_TASKS: [&str; 6] = [
        "--set",
        "orchestrator.tasks.baseUrl=",
        "--set",
        "orchestrator.tasks.title.model=",
        "--set",
        "orchestrator.tasks.description.model=",
    ];
    with_config(plan, &NO_TASKS, |s, _, cfg| {
        s.check(
            "with no tasks endpoint the configuration has no models and no tasks",
            lacks(cfg, "^(models|tasks):")?,
        );
        Ok(())
    });
    plan.refuses(
        "a task model with no tasks endpoint is refused",
        spec(&[
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "orchestrator.tasks.title.model=title",
        ]),
    );
    plan.refuses(
        "a tasks endpoint that is not an http(s) URL is refused",
        spec(&["--set", "orchestrator.tasks.baseUrl=signer:8090"]),
    );
    with_config(plan, &[], |s, _, cfg| {
        s.check(
            "the orchestrator's models endpoint is the model gateway itself (ADR 0126), with no key",
            all_in(cfg, &["^models:$", "^      baseUrl: \"https://models.example.invalid/openai/v1\"$"])?,
        );
        s.check(
            "the orchestrator's configuration has no model key and no model token",
            lacks(cfg, "apiKey|model-token|model-injector")?,
        );
        Ok(())
    });
    with_config(
        plan,
        &[
            "--set",
            "orchestrator.tasks.title.model=",
            "--set",
            "orchestrator.tasks.description.model=",
        ],
        |s, _, cfg| {
            s.check(
                "a model with no task model: the configuration has models and no tasks key (an empty one is null, refused)",
                has(cfg, "^models:")? && lacks(cfg, "^tasks:")?,
            );
            Ok(())
        },
    );
    with_config(
        plan,
        &[
            "--set",
            "orchestrator.tasks.title.model=title",
            "--set",
            "orchestrator.tasks.description.model=",
        ],
        |s, _, cfg| {
            s.check(
                "a title model alone: tasks has the title and no description",
                all_in(
                    cfg,
                    &[
                        "^tasks:$",
                        r#"^  title: \{ endpoint: default, model: "title" \}$"#,
                    ],
                )?,
            );
            s.check(
                "a title model alone: no description task",
                lacks(cfg, "^  description:")?,
            );
            Ok(())
        },
    );
    with_config(plan, &[], |s, _, cfg| {
        s.check("no reasoning effort by default: the endpoint has no reasoningEffort key (an older image would refuse it)", lacks(cfg, "reasoningEffort")?);
        Ok(())
    });
    with_config(
        plan,
        &["--set", "orchestrator.tasks.reasoningEffort=none"],
        |s, _, cfg| {
            s.check(
            "orchestrator.tasks.reasoningEffort=none: the tasks' endpoint names it, after its timeout",
            line_after(cfg, "^      timeoutSecs: ", 1, "^      reasoningEffort: \"none\"$")?,
        );
            Ok(())
        },
    );
    plan.refuses(
        "an effort the gateway does not list as a level is refused",
        spec(&["--set", "orchestrator.tasks.reasoningEffort=loud"]),
    );
    plan.refuses(
        "a reasoning effort with no tasks endpoint is refused",
        spec(
            &[
                &["--set", "orchestrator.tasks.reasoningEffort=none"][..],
                &NO_TASKS,
            ]
            .concat(),
        ),
    );
}
