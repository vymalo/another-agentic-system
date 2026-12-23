//! oauth2-proxy's sessions in Redis (README.md, "Sessions in Redis"): cookie by default, redis by values.

use anyhow::{Context, Result};

use super::text::workload;
use super::text::{
    all_in, awk_out, config_of, count, doc, has, images_ok, lacks, literal_secret_env,
};
use super::{Chart, Plan};
use super::{again, bare, grep, spec};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let redis_values = file("tests/redis.values.yaml");
    // Off (the default): the cookie store, as before. The counts and shapes asserted all through this file are the default render's; here
    // is the absence of everything new.
    plan.require(spec(&[]));
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: oauth2Proxy.sessionStore is cookie by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(awk_out(
                    r#"/^oauth2Proxy:/{m=1} m && /^  sessionStore:/{print $2; exit}"#,
                    &values,
                )?
                .lines()
                .any(|l| l == "cookie"))
            },
        );
    }
    plan.check("cookie (default): nothing of Redis in the render (no flag, no variable, no pod, no property, no policy)", spec(&[]), |out| { lacks(out, "redis|REDIS") });
    plan.check("cookie (default): oauth2-proxy has no --session-store-type flag (the cookie store is the program's default)", spec(&[]), |out| { lacks(out, "session-store-type") });
    plan.check(
        "cookie (default): the session Redis's password property is not read",
        spec(&[]),
        |out| lacks(out, "oauth2_redis_password"),
    );
    // On: the flags, the password from a Secret, a Redis that is a small hardened pod, a policy that lets oauth2-proxy in and nobody else.
    plan.require(spec(&["-f", &redis_values]));
    plan.check("redis: oauth2-proxy is told the redis store and the Service's address, with no credential in the URL", spec(&["-f", &redis_values]), |out| { Ok(grep(&["-Fq"], "--session-store-type=redis", out)?.0 && has(out, r#""--redis-connection-url=redis://another-agentic-oauth2-redis\.another-agentic-system\.svc:6379"$"#)?) });
    plan.check(
        "redis: no password on any command line (no --redis-password, no user:password@ in a URL)",
        spec(&["-f", &redis_values]),
        |out| lacks(out, "--redis-password|redis://[^ ]*@"),
    );
    plan.check("redis: oauth2-proxy reads OAUTH2_PROXY_REDIS_PASSWORD from its own Secret (a secretKeyRef, key of the same name)", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-oauth2-proxy"); all_in(sec, &["^            - name: OAUTH2_PROXY_REDIS_PASSWORD$", "^                  name: another-agentic-oauth2-proxy$", "^                  key: OAUTH2_PROXY_REDIS_PASSWORD$"]) });
    plan.check(
        "redis: no secret-named environment variable has a literal value",
        spec(&["-f", &redis_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check("redis: still no Secret object, no token-looking value", spec(&["-f", &redis_values]), |out| { lacks(out, r"^kind: Secret$|(ghp_|github_pat_|sk-[A-Za-z0-9]{8}|-----BEGIN|AKIA[0-9A-Z]{16}|eyJ[A-Za-z0-9_-]{20})") });
    plan.check("redis: the only place the word requirepass is followed by a value is the printf that writes it from the environment", spec(&["-f", &redis_values]), |out| { requirepass_only_written(out) });
    plan.check(
        "redis: its ConfigMap holds no password (no requirepass, no masterauth, no user line)",
        spec(&["-f", &redis_values]),
        |out| {
            lacks(
                &doc(out, "ConfigMap", "another-agentic-oauth2-redis"),
                "requirepass|masterauth|^ *user ",
            )
        },
    );
    plan.check("redis: the configuration reads the password from a file by include, bounds the memory, keeps no snapshot and no append-only file", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "ConfigMap", "another-agentic-oauth2-redis"); all_in(sec, &["^    include /run/redis-auth/auth.conf$", "^    maxmemory 64mb$", "^    maxmemory-policy volatile-lru$", r#"^    save ""$"#, "^    appendonly no$", "^    protected-mode yes$"]) });
    plan.check("redis: one replica, recreated, uid 999 (the image's redis user), non-root, RuntimeDefault seccomp", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis"); all_in(sec, &["^  replicas: 1$", "^    type: Recreate$", "^        runAsUser: 999$", "^        runAsNonRoot: true$", "^          type: RuntimeDefault$"]) });
    plan.check(
        "redis: no escalation, all capabilities dropped, read-only root, no service account token",
        spec(&["-f", &redis_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis");
            all_in(
                sec,
                &[
                    "^            allowPrivilegeEscalation: false$",
                    r#"^              drop: \["ALL"\]$"#,
                    "^            readOnlyRootFilesystem: true$",
                    "^      automountServiceAccountToken: false$",
                ],
            )
        },
    );
    plan.check("redis: the password is an environment variable from its own Secret (REDIS_PASSWORD and, for redis-cli, REDISCLI_AUTH), never a literal", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis"); all_in(sec, &["^            - name: REDIS_PASSWORD$", "^            - name: REDISCLI_AUTH$", "^                  name: another-agentic-oauth2-redis$", "^                  key: REDIS_PASSWORD$"]) });
    plan.check("redis: the server is started by a shell that writes the password to a file in memory, with no argument that holds it", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis"); all_in(sec, &["umask 077", r#"printf .requirepass "%s"\\n. "\$REDIS_PASSWORD" > /run/redis-auth/auth.conf"#, "exec redis-server /etc/redis/redis.conf", "medium: Memory"]) });
    plan.check(
        "redis: three probes, each reads PONG (redis-cli ping exits 0 when refused)",
        spec(&["-f", &redis_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis");
            Ok(grep(&["-Fc"], "redis-cli ping | grep -q PONG", sec)?
                .1
                .trim()
                == "3"
                && has(sec, "startupProbe:")?
                && has(sec, "livenessProbe:")?
                && has(sec, "readinessProbe:")?)
        },
    );
    plan.check(
        "redis: resource requests and a memory limit, in the values",
        spec(&["-f", &redis_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis");
            all_in(
                sec,
                &[
                    "^                memory: 64Mi$|^              memory: 64Mi$",
                    "^              memory: 128Mi$",
                ],
            )
        },
    );
    plan.check("redis: no persistence by default: the data directory is an emptyDir and no claim is made for it", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-oauth2-redis"); Ok(has(sec, "^        - name: data$")? && lacks(sec, "persistentVolumeClaim")? && count(out, "^kind: PersistentVolumeClaim$", 1)?) });
    plan.check(
        "redis: the image is the one pinned by tag and digest",
        spec(&["-f", &redis_values]),
        |out| has(out, r#"image: "redis:8.8.3-alpine@sha256:[0-9a-f]{64}""#),
    );
    plan.check("redis: every image is ours by commit or a tag with a digest, and one more image than by default (six)", spec(&["-f", &redis_values]), |out| { count(out, "^ *image: ", 6) });
    plan.check("redis: every image is ours by commit or a tag with a digest (the check of the default render)", spec(&["-f", &redis_values]), |out| { images_ok(out) });
    plan.check("redis: a Service on 6379, ClusterIP; six Deployments, six Services, six NetworkPolicies, five ExternalSecrets", spec(&["-f", &redis_values]), |out| { Ok(count(out, "^kind: Deployment$", 6)? && count(out, "^kind: Service$", 6)? && count(out, "^kind: NetworkPolicy$", 6)? && count(out, "^kind: ExternalSecret$", 5)?) });
    plan.check(
        "redis: the Service is the one the URL names",
        spec(&["-f", &redis_values]),
        |out| {
            has(
                &doc(out, "Service", "another-agentic-oauth2-redis"),
                "port: 6379",
            )
        },
    );
    plan.check(
        "redis: no route to it from the edge, no Ingress backend, no new public object",
        spec(&["-f", &redis_values]),
        |out| {
            Ok(count(out, "^kind: Ingress$", 1)?
                && lacks(out, "type: (LoadBalancer|NodePort)")?
                && caddy_file_lacks_redis()?)
        },
    );
    plan.check(
        "redis: its policy is ingress only, from oauth2-proxy's pods, on 6379 only",
        spec(&["-f", &redis_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-oauth2-redis");
            all_in(
                sec,
                &[
                    "^    - Ingress$",
                    "app.kubernetes.io/component: oauth2-proxy$",
                    "^          port: 6379$",
                ],
            )
        },
    );
    plan.check(
        "redis: ... and not from the edge, the web, the orchestrator or the chat agent",
        spec(&["-f", &redis_values]),
        |out| {
            let sec = &doc(out, "NetworkPolicy", "another-agentic-oauth2-redis");
            Ok(!all_in(sec, &["component: (edge|web|orchestrator|chat)$"])?)
        },
    );
    plan.check("redis: ... it restricts no egress: the policy of the search pod is still the only one that would", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-oauth2-redis"); Ok(!all_in(sec, &["^    - Egress$"])?) });
    plan.check("redis: its ExternalSecret reads the property oauth2_redis_password as REDIS_PASSWORD, from the AWS secret on ssegning-aws", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-oauth2-redis"); all_in(sec, &["^    name: another-agentic-oauth2-redis$", "^    - secretKey: REDIS_PASSWORD$", "^        property: oauth2_redis_password$", "^        key: prod/another-agentic/env$", "^    name: ssegning-aws$"]) });
    plan.check("redis: oauth2-proxy's ExternalSecret reads the same property as OAUTH2_PROXY_REDIS_PASSWORD, beside the client and cookie secrets", spec(&["-f", &redis_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-oauth2-proxy"); all_in(sec, &["^    - secretKey: OAUTH2_PROXY_REDIS_PASSWORD$", "^        property: oauth2_redis_password$", "^        property: oauth2_client_secret$", "^        property: oauth2_cookie_secret$"]) });
    plan.check(
        "redis: the password is read from AWS by those two ExternalSecrets and by no other",
        spec(&["-f", &redis_values]),
        |out| count(out, "property: oauth2_redis_password$", 2),
    );
    plan.check("redis: its pod restarts when its configuration changes or the secrets change shape (checksums)", spec(&["-f", &redis_values]), |out| { has(&workload(out, "another-agentic-oauth2-redis")?, "checksum/config:") });
    plan.check(
        "redis: oauth2-proxy's pod and the Redis's both carry the checksum of the secrets",
        spec(&["-f", &redis_values]),
        |out| count(out, "checksum/secrets:", 4),
    );
    plan.runs(
        "redis: the password's property is a value (a rename is a values change)",
        vec![bare(
            "x",
            "a",
            &[
                "-f",
                &file("tests/redis.values.yaml"),
                "--set",
                "externalSecrets.properties.oauth2RedisPassword=other_pw",
            ],
        )],
        |r| count(&r[0].out, "property: other_pw$", 2),
    );
    // The configuration of the orchestrator and the rest of the render are not touched.
    plan.check("redis: the orchestrator's configuration is the default one (a production, jwt, fail-closed configuration)", spec(&["-f", &redis_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  environment: production$", "^  mode: jwt$", "^  defaultRole: null$"]) });
    plan.check("redis: every other flag of oauth2-proxy is still there (role, secure cookie, PKCE, refresh)", spec(&["-f", &redis_values]), |out| { all_in(out, &["--", "--allowed-role=another-agentic:user", "--cookie-secure=true", "--code-challenge-method=S256", "--cookie-refresh=10m", "--cookie-expire=12h"]) });
    // Persistence is a value: the append-only file on a volume, not kept when the release goes.
    plan.require(spec(&[
        "-f",
        &redis_values,
        "--set",
        "oauth2Proxy.redis.persistence.enabled=true",
        "--set",
        "oauth2Proxy.redis.persistence.size=2Gi",
        "--set",
        "oauth2Proxy.redis.persistence.storageClass=fast",
    ]));
    plan.check(
        "redis with persistence: a claim of the size and the class in the values",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.persistence.enabled=true",
            "--set",
            "oauth2Proxy.redis.persistence.size=2Gi",
            "--set",
            "oauth2Proxy.redis.persistence.storageClass=fast",
        ]),
        |out| {
            let sec = &doc(
                out,
                "PersistentVolumeClaim",
                "another-agentic-oauth2-redis-data",
            );
            all_in(
                sec,
                &[
                    r#"^      storage: "2Gi"$"#,
                    r#"^  storageClassName: "fast"$"#,
                ],
            )
        },
    );
    plan.check(
        "redis with persistence: the pod mounts that claim as its data directory",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.persistence.enabled=true",
            "--set",
            "oauth2Proxy.redis.persistence.size=2Gi",
            "--set",
            "oauth2Proxy.redis.persistence.storageClass=fast",
        ]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-oauth2-redis"),
                "claimName: another-agentic-oauth2-redis-data$",
            )
        },
    );
    plan.check(
        "redis with persistence: an append-only file, still no snapshot",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.persistence.enabled=true",
            "--set",
            "oauth2Proxy.redis.persistence.size=2Gi",
            "--set",
            "oauth2Proxy.redis.persistence.storageClass=fast",
        ]),
        |out| {
            let sec = &doc(out, "ConfigMap", "another-agentic-oauth2-redis");
            all_in(
                sec,
                &[
                    "^    appendonly yes$",
                    "^    appendfsync everysec$",
                    r#"^    save ""$"#,
                ],
            )
        },
    );
    plan.check("redis with persistence: its claim is not kept by Helm or Argo CD (a session is disposable), unlike the artifacts'", spec(&["-f", &redis_values, "--set", "oauth2Proxy.redis.persistence.enabled=true", "--set", "oauth2Proxy.redis.persistence.size=2Gi", "--set", "oauth2Proxy.redis.persistence.storageClass=fast"]), |out| { lacks(&doc(out, "PersistentVolumeClaim", "another-agentic-oauth2-redis-data"), "resource-policy|argocd") });
    plan.require(spec(&[
        "-f",
        &redis_values,
        "--set",
        "oauth2Proxy.redis.maxMemory=1gb",
        "--set",
        "oauth2Proxy.redis.resources.limits.memory=2Gi",
    ]));
    plan.check(
        "redis: the memory bound and the resources are values",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.maxMemory=1gb",
            "--set",
            "oauth2Proxy.redis.resources.limits.memory=2Gi",
        ]),
        |out| Ok(has(out, "^    maxmemory 1gb$")? && has(out, "^              memory: 2Gi$")?),
    );
    // The other shapes the values allow.
    plan.require(spec(&[
        "-f",
        &redis_values,
        "--set",
        "networkPolicy.enabled=false",
    ]));
    plan.check(
        "redis, NetworkPolicies off: none is rendered",
        spec(&["-f", &redis_values, "--set", "networkPolicy.enabled=false"]),
        |out| lacks(out, "^kind: NetworkPolicy$"),
    );
    plan.require(spec(&[
        "-f",
        &redis_values,
        "--set",
        "externalSecrets.enabled=false",
    ]));
    plan.check("redis, ExternalSecrets off: none rendered, the pods still name the Secrets (the deployment's own: oauth2-proxy's and the Redis's)", spec(&["-f", &redis_values, "--set", "externalSecrets.enabled=false"]), |out| { Ok(lacks(out, "^kind: ExternalSecret$")? && has(out, "key: OAUTH2_PROXY_REDIS_PASSWORD$")? && has(out, "name: another-agentic-oauth2-redis$")?) });
    plan.require(spec(&[
        "-f",
        &redis_values,
        "-f",
        &file("tests/web-search.values.yaml"),
        "-f",
        &file("tests/sharing.values.yaml"),
        "-f",
        &file("tests/coder-db.values.yaml"),
    ]));
    plan.check(
        "redis beside the search pod, sharing and the coder's database: still no Secret object",
        spec(&[
            "-f",
            &redis_values,
            "-f",
            &file("tests/web-search.values.yaml"),
            "-f",
            &file("tests/sharing.values.yaml"),
            "-f",
            &file("tests/coder-db.values.yaml"),
        ]),
        |out| lacks(out, "^kind: Secret$"),
    );
    plan.check(
        "redis beside the other options: every image is pinned",
        spec(&[
            "-f",
            &redis_values,
            "-f",
            &file("tests/web-search.values.yaml"),
            "-f",
            &file("tests/sharing.values.yaml"),
            "-f",
            &file("tests/coder-db.values.yaml"),
        ]),
        images_ok,
    );
    plan.check(
        "redis beside the other options: no secret-named variable has a literal value",
        spec(&[
            "-f",
            &redis_values,
            "-f",
            &file("tests/web-search.values.yaml"),
            "-f",
            &file("tests/sharing.values.yaml"),
            "-f",
            &file("tests/coder-db.values.yaml"),
        ]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.require(spec(&[]));
    plan.runs(
        "redis: turning it off again gives back the default render",
        vec![spec(&[]), again(spec(&[]))],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: a session store that is not cookie or redis",
        spec(&["--set", "oauth2Proxy.sessionStore=memcached"]),
    );
    plan.refuses(
        "refused: a session store spelled with a capital (a closed set)",
        spec(&["--set", "oauth2Proxy.sessionStore=Redis"]),
    );
    plan.refuses("refused: the redis store with no AWS property for its password (add it to the AWS secret first)", spec(&["-f", &redis_values, "--set", "externalSecrets.properties.oauth2RedisPassword="]));
    plan.refuses(
        "refused: the redis store with an image that has no digest",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.image.digest=",
        ]),
    );
    plan.refuses(
        "refused: the redis store with a short digest",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.image.digest=sha256:abc",
        ]),
    );
    plan.refuses(
        "refused: the redis store on the latest tag",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.image.tag=latest",
        ]),
    );
    plan.refuses(
        "refused: the redis store with a memory bound that is not one",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            "oauth2Proxy.redis.maxMemory=lots",
        ]),
    );
    plan.refuses(
        "refused: the redis store with a memory bound that is a line of configuration",
        spec(&[
            "-f",
            &redis_values,
            "--set",
            r#"oauth2Proxy.redis.maxMemory=64mb\nrequirepass x"#,
        ]),
    );
    plan.refuses(
        "refused: the redis store with persistence as a string (the string false would be on)",
        spec(&[
            "-f",
            &redis_values,
            "--set-string",
            "oauth2Proxy.redis.persistence.enabled=false",
        ]),
    );
    plan.accepts("the redis store with ExternalSecrets off needs no property name (the Secrets are the deployment's)", spec(&["-f", &redis_values, "--set", "externalSecrets.enabled=false", "--set", "externalSecrets.properties.oauth2RedisPassword="]));
    plan.accepts(
        "the cookie store does not ask for the Redis's property, image or memory bound",
        spec(&[
            "--set",
            "externalSecrets.properties.oauth2RedisPassword=",
            "--set",
            "oauth2Proxy.redis.image.digest=",
            "--set",
            "oauth2Proxy.redis.maxMemory=lots",
        ]),
    );
}

/// The only `requirepass` outside a comment is the printf that writes it from the environment.
fn requirepass_only_written(render: &str) -> Result<bool> {
    let lines = grep(&["-E"], "requirepass", render)?.1;
    let code = grep(&["-Ev"], "^ *#", &lines)?.1;
    let other = grep(
        &["-Ev"],
        r#"printf .requirepass "%s"\\n. "\$REDIS_PASSWORD""#,
        &code,
    )?;
    Ok(!other.0)
}

/// The chart's Caddyfile says nothing of Redis.
fn caddy_file_lacks_redis() -> Result<bool> {
    let path = root().join("deploy/chart/files/Caddyfile");
    // As in the shell, a file that cannot be read has no such line.
    let caddyfile = std::fs::read_to_string(path).unwrap_or_default();
    lacks(&caddyfile, "redis")
}
