//! The public files host of RustFS (ADR 0058, A5.2): `rustfs.ingress`, and the large-file keys of the
//! orchestrator, all off by default.
//!
//! Off: nothing of it is rendered and the orchestrator's configuration has none of its keys (the
//! pinned image need not know them). On: a Traefik Ingress with TLS in front of a small Caddy proxy
//! (the edge's pinned image) in front of the RustFS Service, and the proxy is the wall: only the
//! artifact keys, only GET, HEAD, OPTIONS (PUT only with uploads), only a signed query, the three
//! security headers, CORS for the listed origins alone, no query string in its logs.
//! `cargo xtask chart files-host-proof` runs this Caddyfile against a real RustFS; the goldens pin
//! its text (regenerate them with `UPDATE_GOLDEN=1 sh deploy/chart/tests/render-check.sh`, and read
//! the diff).

use anyhow::{Context, Result};

use super::text::{
    all_in, awk_out, config_of, count, doc, has, images, images_ok, lacks, plain_secret_in_config,
};
use super::{Chart, Plan};
use super::{awk_env, grep, spec};
use crate::util::root;

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let rf_values = file("tests/rustfs.values.yaml");
    let fh_values = file("tests/files-host.values.yaml");
    let fhu_values = file("tests/files-host-uploads.values.yaml");
    plan.require(spec(&[]));
    plan.check("files host off (default): no proxy, no Ingress for it, no Service, no policy and no certificate Secret name anywhere", spec(&[]), |out| { Ok(!has(out, "another-agentic-files|files-host|files-tls")?) });
    plan.check("files host off (default): the configuration has none of the keys of the large files (the pinned image need not know them)", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "(publicEndpoint|downloads|presignTtlSecs|maxPerJobBytes|upload):") });
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: the files host is off by default, with no host (the deployment's own)",
            move || values_has(&values, "^  ingress:$", "    enabled: false"),
        );
    }
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: ... no host", move || {
            values_has(&values, "^  ingress:$", r#"    host: """#)
        });
    }
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: uploads are off by default", move || {
            values_has(&values, "^    upload:$", "      enabled: false")
        });
    }
    {
        let values = file("values.yaml");
        plan.plain("values.yaml: the downloads are streamed, and no public endpoint, lifetime or job limit is set", move || { let values = std::fs::read_to_string(&values).context("read values.yaml")?; Ok(has(&values, "^      downloads: stream$")? && has(&values, r#"^      publicEndpoint: ""$"#)? && has(&values, "^      presignTtlSecs: null$")? && has(&values, "^    maxPerJobBytes: null$")?) });
    }
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: the owner's files host is not a default (home-os sets it)",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                lacks(&values, r"^ *[a-z].*agentic-files\.servers")
            },
        );
    }
    plan.require(spec(&[
        "-f",
        &rf_values,
        "--set",
        "networkPolicy.ingressControllerNamespace=traefik",
    ]));
    plan.check("RustFS on, files host off: no proxy, and RustFS's policy admits the orchestrator and the bucket Job only", spec(&["-f", &rf_values, "--set", "networkPolicy.ingressControllerNamespace=traefik"]), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-rustfs"); Ok(lacks(out, "another-agentic-files|files-tls")? && lacks(sec, "component: files$")?) });
    plan.check(
        "RustFS on, files host off: no public endpoint in the configuration",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "networkPolicy.ingressControllerNamespace=traefik",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "publicEndpoint")
        },
    );
    plan.require(spec(&["-f", &rf_values, "-f", &fh_values]));
    plan.check(
        "files host on: two Ingresses (the app's and the files host's), both on traefik",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        two_ingresses,
    );
    plan.check("files host on: its Ingress is for the files host, TLS from the app's cluster issuer, the certificate in a Secret of its own", spec(&["-f", &rf_values, "-f", &fh_values]), |out| { let sec = &doc(out, "Ingress", "another-agentic-files"); all_in(sec, &[r#"^    - host: "agentic-files.example.org"$"#, r#"cert-manager.io/cluster-issuer: "cert-cloudflare""#, r#"^        - "agentic-files.example.org"$"#, "secretName: another-agentic-files-tls$"]) });
    plan.check(
        "files host on: its Ingress sends the whole host to the proxy and to nothing else",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| {
            let sec = &doc(out, "Ingress", "another-agentic-files");
            all_in(
                sec,
                &[
                    "^          - path: /$",
                    "^            pathType: Prefix$",
                    "name: another-agentic-files$",
                    "^                  name: http$",
                ],
            )
        },
    );
    plan.check(
        "files host on: the app's Ingress still goes to the edge, for the app's host",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        app_ingress_kept,
    );
    plan.check(
        "files host on: its Service is a ClusterIP on 8080, nothing else",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| {
            let sec = &doc(out, "Service", "another-agentic-files");
            all_in(
                sec,
                &[
                    "^  type: ClusterIP$",
                    "^      port: 8080$",
                    "component: files$",
                ],
            )
        },
    );
    plan.check("files host on: the configuration signs for the files host (publicEndpoint is https://<host>)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &[r#"^    publicEndpoint: "https://agentic-files.example.org"$"#]) });
    plan.check("files host on: ... and writes nothing else of the large files (the redirect, the lifetime, the job limit, the upload)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "(downloads|presignTtlSecs|maxPerJobBytes|upload):") });
    plan.check(
        "files host on: the proxy runs the edge's image, by tag and digest",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        same_image,
    );
    plan.check(
        "files host on: every image is still ours by commit or a tag with a digest",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        images_ok,
    );
    plan.check(
        "files host on: one replica, uid 65532, non-root, RuntimeDefault, no service account token",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-files");
            all_in(
                sec,
                &[
                    "^  replicas: 1$",
                    "runAsUser: 65532$",
                    "runAsNonRoot: true$",
                    "type: RuntimeDefault$",
                    "automountServiceAccountToken: false$",
                ],
            )
        },
    );
    plan.check("files host on: read-only root, no escalation, every capability dropped (NET_BIND_SERVICE back, as the edge: the binary's file capability)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-files"); all_in(sec, &["readOnlyRootFilesystem: true$", "allowPrivilegeEscalation: false$", r#"drop: \["ALL"\]$"#, r#"add: \["NET_BIND_SERVICE"\]$"#]) });
    plan.check(
        "files host on: the probes are TCP (no health path is routed on the public host)",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| tcp_probes_only(&doc(out, "Deployment", "another-agentic-files")),
    );
    plan.check("files host on: the Caddyfile is mounted read-only, the writable places are small emptyDirs", spec(&["-f", &rf_values, "-f", &fh_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-files"); all_in(sec, &["mountPath: /etc/caddy$", "readOnly: true$", "sizeLimit: 16Mi$"]) });
    plan.check("files host on: it holds no secret (no Secret, no secret environment variable, no credential of RustFS)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| { let sec = &doc(out, "Deployment", "another-agentic-files"); Ok(!has(sec, "secretKeyRef|secretName|RUSTFS_|ACCESS_KEY|SECRET")?) });
    plan.check(
        "files host on: it restarts when its Caddyfile changes",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-files");
            all_in(sec, &["checksum/config: [0-9a-f]{64}$"])
        },
    );
    plan.check(
        "files host on: limits and requests are set",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-files");
            all_in(sec, &["limits:$", "memory: 128Mi$", "requests:$"])
        },
    );
    plan.check("files host on: a Deployment and a NetworkPolicy more than with RustFS alone, no new ExternalSecret, no Secret", spec(&["-f", &rf_values, "-f", &fh_values]), object_counts);
    // The proxy's Caddyfile.
    plan.check("files host on: Caddy's admin API is off, there is no automatic HTTPS, Traefik is the trusted proxy", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fline(out, &["admin off", "auto_https off", "trusted_proxies static private_ranges"]));
    plan.check("files host on: the artifact keys are the only route: the bucket, a thread's uuid and the SHA-256, matched on the path decoded once (not cleaned)", spec(&["-f", &rf_values, "-f", &fh_values]), route_matcher);
    plan.check("files host on: ... and a path with any % in it is refused (it is not a key: %2F, %61 and %2e%2e would match decoded and reach RustFS encoded); a % in the query is not", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fin(out, "@artifact {", &["not vars_regexp {http.request.uri} ^[^?]*%"]));
    plan.check("files host on: ... and not on a cleaned path (path_regexp folds // and /../ into a path that matches while RustFS is sent the one that does not)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| lacks(&files_caddyfile(out)?, "path_regexp|^[[:space:]]+path "));
    // Helm 4 ends a rendered document with a blank line, which is not part of the Caddyfile: the last handle is the last
    // non-blank line, as it was under Helm 3 (ADR 0105).
    plan.check(
        "files host on: everything else is a 404 whatever the method (the last handle)",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        last_handle_404,
    );
    plan.check(
        "files host on: the only upstream is the RustFS Service on 9000",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        one_upstream,
    );
    plan.check("files host on: no file server, redirect, rewrite, sign-in or template: a proxy and nothing else", spec(&["-f", &rf_values, "-f", &fh_values]), |out| lacks(&files_caddyfile(out)?, "^[[:space:]]*(file_server|redir|rewrite|uri|forward_auth|basic_auth|templates|php_fastcgi|root|try_files|encode)([[:space:]]|$)"));
    plan.check("files host on: without uploads the methods are GET, HEAD and OPTIONS, and PUT and the upload's limits are nowhere in the file (the one body limit is the GET and HEAD's)", spec(&["-f", &rf_values, "-f", &fh_values]), no_put);
    plan.check("files host on: a GET or HEAD may carry one byte of body at most (request_body max_size 1: 0 would be no limit), uploads or not", spec(&["-f", &rf_values, "-f", &fh_values]), read_limited);
    plan.check("files host on: an OPTIONS that is a preflight of nobody is answered by the proxy (204) and never reaches RustFS: the block has its respond, and no reverse_proxy", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fin(out, "handle @options {", &["respond 204", r#"header Allow "GET, HEAD, OPTIONS""#]));
    plan.check(
        "files host on: ... the OPTIONS block holds no proxying",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        no_proxy_in_options,
    );
    plan.check("files host on: the three security headers, and no Server and no Via, are one snippet (hardening), applied to the routes and again in handle_errors, where Caddy's own 413 and 502 are answered", spec(&["-f", &rf_values, "-f", &fh_values]), hardening_everywhere);
    plan.check("files host on: no compression is added or undone, and what a hop in front says about the caller (Forwarded, X-Forwarded-Host|Proto|Port|Server, X-Real-Ip) and the Cookie are not passed on", spec(&["-f", &rf_values, "-f", &fh_values]), no_forwarding);
    plan.check(
        "files host on: X-Forwarded-For is kept (it is for RustFS's own log)",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| lacks(&files_caddyfile(out)?, "header_up -X-Forwarded-For"),
    );
    plan.check(
        "files host on: any other method is a 405 that says which are served",
        spec(&["-f", &rf_values, "-f", &fh_values]),
        |out| {
            fline(
                out,
                &[
                    r#"header @method Allow "GET, HEAD, OPTIONS""#,
                    r#"respond @method "method not allowed" 405"#,
                ],
            )
        },
    );
    plan.check("files host on: a query without a 64-digit signature is a 403 (the proxy's, with its own words)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fline(out, &["@unsigned not vars_regexp {query} (^|&)X-Amz-Signature=[0-9a-f]{64}(&|$)", r#"respond @unsigned "a signed URL is required" 403"#]));
    plan.check("files host on: a query with a member the presigner does not write (an S3 subresource: uploads, acl, tagging, ...) is a 403", spec(&["-f", &rf_values, "-f", &fh_values]), strange_query);
    plan.check("files host on: the Authorization header is dropped on its way to RustFS (only a signature in the query authenticates)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fline(out, &["header_up -Authorization"]));
    plan.check("files host on: the Host header is not rewritten (SigV4 signs the public host; Caddy keeps it)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| lacks(&files_caddyfile(out)?, r#"header_up (-)?Host|http\.request\.(host|hostport)|\{upstream"#));
    plan.check("files host on: the security headers RustFS lacks are set (deferred: replaced, not added) on every answer", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fline(out, &[">X-Content-Type-Options nosniff", r#">Content-Security-Policy "default-src 'none'; sandbox""#, ">Referrer-Policy no-referrer"]));
    plan.check("files host on: RustFS's own Access-Control-* headers are dropped (exactly one layer sets them)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| fline(out, &["header_down -Access-Control-Allow-Origin", "header_down -Access-Control-Allow-Methods", "header_down -Access-Control-Allow-Headers", "header_down -Access-Control-Allow-Credentials", "header_down -Access-Control-Expose-Headers", "header_down -Access-Control-Max-Age"]));
    plan.check("files host on: no origin listed means no CORS at all: no preflight, no origin matcher, no Vary, no header of ours named Access-Control", spec(&["-f", &rf_values, "-f", &fh_values]), |out| lacks(&files_caddyfile(out)?, "@preflight|@origin|Vary|^[[:space:]]+header [^ ]*[ ]?Access-Control"));
    plan.check("files host on: the access log and the default log (runtime and errors) both run through the filter that empties the query string and drops the Referer", spec(&["-f", &rf_values, "-f", &fh_values]), log_without_query);
    plan.check("files host on: the Caddyfile of the default shape is the golden's, byte for byte (tests/golden/files-host.Caddyfile)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| golden_files(out, "files-host.Caddyfile"));
    plan.check("files host on: RustFS admits the orchestrator, the bucket Job and the proxy, on 9000 only, and still nobody else (agents come in through the public host)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| rustfs_admits_proxy(&doc(out, "NetworkPolicy", "another-agentic-rustfs")));
    plan.check("files host on: its policy admits its port from the ingress controller's namespace and from nowhere else (the namespace is required: an open proxy would trust forwarding headers from any pod)", spec(&["-f", &rf_values, "-f", &fh_values]), |out| proxy_from_controller(&doc(out, "NetworkPolicy", "another-agentic-files")));
    plan.check("files host on: it may go out to DNS and to RustFS on 9000, to no address block, no port 443 and no other pod", spec(&["-f", &rf_values, "-f", &fh_values]), |out| proxy_out_narrow(&doc(out, "NetworkPolicy", "another-agentic-files")));
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "networkPolicy.ingressControllerNamespace=ingress-nginx",
    ]));
    plan.check("files host on, another ingress controller's namespace named: only that namespace reaches the proxy, on 8080", spec(&["-f", &rf_values, "-f", &fh_values, "--set", "networkPolicy.ingressControllerNamespace=ingress-nginx"]), |out| { let sec = &doc(out, "NetworkPolicy", "another-agentic-files"); all_in(sec, &["kubernetes.io/metadata.name: ingress-nginx$", "port: 8080$"]) });
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "networkPolicy.enabled=false",
        "--set",
        "networkPolicy.ingressControllerNamespace=",
    ]));
    plan.check("files host on, NetworkPolicies off (and so no namespace needed): none is rendered, the proxy still is", spec(&["-f", &rf_values, "-f", &fh_values, "--set", "networkPolicy.enabled=false", "--set", "networkPolicy.ingressControllerNamespace="]), proxy_without_policies);
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "rustfs.ingress.enabled=false",
    ]));
    plan.runs(
        "files host: turning it off again gives back the RustFS-only render, byte for byte",
        vec![
            spec(&[
                "-f",
                &rf_values,
                "-f",
                &fh_values,
                "--set",
                "rustfs.ingress.enabled=false",
            ]),
            spec(&[
                "-f",
                &rf_values,
                "--set",
                "networkPolicy.ingressControllerNamespace=traefik",
            ]),
        ],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "rustfs.ingress.clusterIssuer=cert-other",
        "--set",
        "rustfs.ingress.className=other",
        "--set",
        "rustfs.ingress.tlsSecretName=files-cert",
        "--set",
        r#"rustfs.ingress.annotations.example\.org/x=y"#,
    ]));
    plan.check("files host: an issuer, a class, a certificate Secret and an annotation of its own override the app's", spec(&["-f", &rf_values, "-f", &fh_values, "--set", "rustfs.ingress.clusterIssuer=cert-other", "--set", "rustfs.ingress.className=other", "--set", "rustfs.ingress.tlsSecretName=files-cert", "--set", r#"rustfs.ingress.annotations.example\.org/x=y"#]), |out| { let sec = &doc(out, "Ingress", "another-agentic-files"); all_in(sec, &[r#"cert-manager.io/cluster-issuer: "cert-other""#, "^  ingressClassName: other$", "secretName: files-cert$", r#"example.org/x: "y"$"#]) });
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "rustfs.ingress.proxy.replicas=2",
    ]));
    plan.check(
        "files host: two replicas of the proxy are fine (it holds no state)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.proxy.replicas=2",
        ]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-files"),
                "^  replicas: 2$",
            )
        },
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "orchestrator.artifacts.s3.prefix=/prod//agentic/",
        "--set",
        "orchestrator.artifacts.s3.bucket=my.bucket",
    ]));
    plan.check("files host on, a bucket and a prefix: the route is the store's key, the prefix as the store joins it (/prod//agentic/ is prod/agentic), dots escaped", spec(&["-f", &rf_values, "-f", &fh_values, "--set", "orchestrator.artifacts.s3.prefix=/prod//agentic/", "--set", "orchestrator.artifacts.s3.bucket=my.bucket"]), |out| fin(out, "@artifact {", &[r#"vars_regexp {http.request.uri.path} ^/my\.bucket/prod/agentic/threads/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/[0-9a-f]{64}$"#]));
    // With CORS and uploads.
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "-f",
        &fhu_values,
    ]));
    plan.check("uploads on: the configuration has the job limit, the upload with its limits, and the public endpoint", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^  maxPerJobBytes: 1073741824$", "^  upload:$", "^    maxBytes: 1073741824$", "^    ttlSecs: 300$", r#"^    publicEndpoint: "https://agentic-files.example.org"$"#]) });
    plan.check(
        "uploads on: every secret key of the configuration is still a reference",
        spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "uploads on: PUT is served, and no other method is",
        spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]),
        |out| {
            fline(
                out,
                &[
                    "@method not method GET HEAD OPTIONS PUT",
                    r#"header @method Allow "GET, HEAD, OPTIONS, PUT""#,
                ],
            )
        },
    );
    plan.check("uploads on: a PUT body is at most upload.maxBytes (a ceiling the bucket does not have: content-length cannot be signed)", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| fline(out, &["@put method PUT", "request_body @put {", "max_size 1073741824"]));
    plan.check("uploads on: the signature rules, the Authorization drop and the 404 are those of the default shape", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| fline(out, &[r#"respond @unsigned "a signed URL is required" 403"#, r#"respond @strange "a signed URL is required" 403"#, "header_up -Authorization", "handle {", r#"respond "not found" 404"#]));
    plan.check("CORS: each listed origin is matched exactly, by its own matcher, and answered as itself", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| fline(out, &["header Origin https://agentic.servers.segning.pro", "header Origin tauri://localhost", r#"header @origin0 Access-Control-Allow-Origin "https://agentic.servers.segning.pro""#, r#"header @origin1 Access-Control-Allow-Origin "tauri://localhost""#]));
    plan.check("CORS: two origins, each answered on its preflight and on its reads (four lines): no wildcard and no echo of the request's Origin", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), cors_origin_count);
    plan.check("CORS: the methods are GET, HEAD and OPTIONS, never PUT (uploads come from agents, not browsers), the headers DPoP and Range, no credentials", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), cors_never_put);
    plan.check("CORS: the answer varies by Origin, a preflight is answered here (204) and never reaches RustFS, and Content-Disposition, Content-Length and Content-Range are exposed", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| fline(out, &["header Vary Origin", "handle @preflight0 {", "handle @preflight1 {", "respond 204", "header Access-Control-Max-Age 600", r#"header @origin0 Access-Control-Expose-Headers "Content-Disposition, Content-Length, Content-Range""#]));
    plan.check("CORS: a preflight needs a requested method and an origin of the list; any other OPTIONS is a 204 with no CORS header", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| fline(out, &["header Access-Control-Request-Method *", "@options method OPTIONS", "handle @options {", r#"header Allow "GET, HEAD, OPTIONS, PUT""#]));
    plan.check("uploads on with CORS: the Caddyfile is the golden's, byte for byte (tests/golden/files-host-uploads.Caddyfile)", spec(&["-f", &rf_values, "-f", &fh_values, "-f", &fhu_values]), |out| golden_files(out, "files-host-uploads.Caddyfile"));
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "rustfs.ingress.corsOrigins={https://a.example}",
    ]));
    plan.check(
        "CORS without uploads: one origin, and still no PUT anywhere in the file",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={https://a.example}",
        ]),
        cors_without_put,
    );
    // The redirect of downloads and the lifetime of its URL are written only when asked for.
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "-f",
        &file("tests/files-host-redirect.values.yaml"),
    ]));
    plan.check(
        "downloads: redirect and a lifetime are written under artifacts.s3, and only then",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "-f",
            &file("tests/files-host-redirect.values.yaml"),
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["^    downloads: redirect$", "^    presignTtlSecs: 120$"],
            )
        },
    );
    plan.require(spec(&[
        "-f",
        &rf_values,
        "-f",
        &fh_values,
        "--set",
        "orchestrator.artifacts.s3.downloads=stream",
    ]));
    plan.check(
        "downloads: stream, said out loud, writes nothing (the orchestrator's own default)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.s3.downloads=stream",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "downloads")
        },
    );
    plan.accepts(
        "a public endpoint named by the deployment, equal to the files host's, renders",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.s3.publicEndpoint=https://agentic-files.example.org",
        ]),
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.artifacts.store=s3",
        "--set",
        "orchestrator.artifacts.s3.bucket=my-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        "--set",
        "orchestrator.artifacts.s3.publicEndpoint=https://files.example.org",
        "--set",
        "orchestrator.artifacts.upload.enabled=true",
        "--set",
        "orchestrator.artifacts.upload.maxBytes=1000",
    ]));
    plan.check("a public endpoint of another S3 server, with no files host of ours: written as given, uploads on, and no proxy anywhere", spec(&["--set", "orchestrator.artifacts.store=s3", "--set", "orchestrator.artifacts.s3.bucket=my-files", "--set", "orchestrator.artifacts.s3.endpoint=https://s3.example.org", "--set", "orchestrator.artifacts.s3.publicEndpoint=https://files.example.org", "--set", "orchestrator.artifacts.upload.enabled=true", "--set", "orchestrator.artifacts.upload.maxBytes=1000"]), other_server_endpoint);
    plan.refused_saying(
        "it needs rustfs.enabled",
        "the files host without RustFS (it fronts the RustFS of this release)",
        spec(&[
            "--set",
            "orchestrator.artifacts.store=s3",
            "--set",
            "orchestrator.artifacts.s3.bucket=my-files",
            "--set",
            "rustfs.ingress.enabled=true",
            "--set",
            "rustfs.ingress.host=files.example.org",
        ]),
    );
    plan.refused_saying(
        "rustfs.ingress.host is required",
        "the files host with no host name",
        spec(&["-f", &rf_values, "--set", "rustfs.ingress.enabled=true"]),
    );
    plan.refused_saying(
        "rustfs.ingress.host must be a lower-case DNS name",
        "the files host named like a URL",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.host=https://files.example.org",
        ]),
    );
    plan.refused_saying(
        "must not be the app's host",
        "the files host named like the app's",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.host=agentic.servers.segning.pro",
        ]),
    );
    plan.refused_saying(
        "is 64 characters, at most 63",
        "a files host with a label of 64 characters (a DNS label is at most 63)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            &format!("rustfs.ingress.host={}.example.org", "b".repeat(64)),
        ]),
    );
    plan.refused_saying(
        "is 254 characters, at most 253",
        "a files host of 254 characters (a DNS name is at most 253)",
        spec(&["-f", &rf_values, "-f", &fh_values, "--set", &long_host(62)]),
    );
    plan.accepts(
        "a files host of exactly 253 characters, with labels of 63, renders",
        spec(&["-f", &rf_values, "-f", &fh_values, "--set", &long_host(61)]),
    );
    plan.accepts(
        "a files host with a label of exactly 63 characters renders",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            &format!("rustfs.ingress.host={}.example.org", "b".repeat(63)),
        ]),
    );
    plan.accepts(
        "a files host with 60-character labels renders",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            &format!("rustfs.ingress.host={}.example.org", "a".repeat(60)),
        ]),
    );
    plan.refused_saying("needs networkPolicy.ingressControllerNamespace", "the files host with the NetworkPolicies on and no ingress controller namespace (the proxy trusts the private ranges' forwarding headers: it must not be open to any pod)", spec(&["-f", &rf_values, "-f", &fh_values, "--set", "networkPolicy.ingressControllerNamespace="]));
    plan.accepts(
        "the same with the NetworkPolicies off renders (the cluster's to guarantee then)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "networkPolicy.ingressControllerNamespace=",
            "--set",
            "networkPolicy.enabled=false",
        ]),
    );
    plan.accepts("no files host, the NetworkPolicies on and no ingress controller namespace: the edge's rule is unchanged, it still renders (this is not asked of the edge)", spec(&["-f", &rf_values, "--set", "networkPolicy.ingressControllerNamespace="]));
    plan.refused_saying(
        "needs a cert-manager ClusterIssuer",
        "the files host with no cluster issuer anywhere",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "ingress.clusterIssuer=",
        ]),
    );
    plan.refused_saying(
        "rustfs.ingress.enabled must be true or false",
        "rustfs.ingress.enabled as a string (the string false would be on)",
        spec(&[
            "-f",
            &rf_values,
            "--set-string",
            "rustfs.ingress.enabled=false",
        ]),
    );
    plan.refused_saying(
        "is not one exact origin",
        "a wildcard CORS origin",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={*}",
        ]),
    );
    plan.refused_saying(
        "is not one exact origin",
        "a CORS origin with a path",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={https://a.example/app}",
        ]),
    );
    plan.refused_saying(
        "is not one exact origin",
        "a CORS origin with a trailing slash",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={https://a.example/}",
        ]),
    );
    plan.refused_saying(
        "is not one exact origin",
        "a CORS origin in capitals (the browser sends it lower case)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={https://A.example}",
        ]),
    );
    plan.refused_saying(
        "is http:// off this machine",
        "a CORS origin in http:// off this machine",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={http://a.example}",
        ]),
    );
    plan.refused_saying(
        "names its scheme's default port",
        "a CORS origin with its scheme's default port",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={https://a.example:443}",
        ]),
    );
    plan.refused_saying(
        "is listed twice",
        "a CORS origin listed twice",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "rustfs.ingress.corsOrigins={https://a.example,https://a.example}",
        ]),
    );
    plan.refused_saying(
        "must be a list of origins",
        "CORS origins as a string",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set-string",
            "rustfs.ingress.corsOrigins=https://a.example",
        ]),
    );
    plan.accepts("CORS origins of this machine in http:// render (a loopback port, a name under .localhost)", spec(&["-f", &rf_values, "-f", &fh_values, "--set", "rustfs.ingress.corsOrigins={http://127.0.0.1:1420,http://tauri.localhost,https://chat.example:8443}"]));
    plan.refused_saying(
        "leave it empty",
        "a public endpoint that is not the files host's, with the files host on",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.s3.publicEndpoint=https://other.example.org",
        ]),
    );
    plan.refused_saying(
        "must be https",
        "a public endpoint in http (exit 78 in production)",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.publicEndpoint=http://files.example.org",
        ]),
    );
    plan.refused_saying(
        "an https URL with a host and no credentials",
        "a public endpoint with credentials",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.publicEndpoint=https://u:p@files.example.org",
        ]),
    );
    plan.refused_saying(
        "an https URL with a host and no credentials",
        "a public endpoint with a query",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.publicEndpoint=https://files.example.org/?x=1",
        ]),
    );
    plan.refused_saying(
        "needs orchestrator.artifacts.store: s3",
        "a public endpoint with the directory store (nothing is presigned)",
        spec(&[
            "--set",
            "orchestrator.artifacts.s3.publicEndpoint=https://files.example.org",
        ]),
    );
    plan.refused_saying(
        "needs a public endpoint",
        "downloads: redirect with no public endpoint (exit 78: the browser would have no host)",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.s3.downloads=redirect",
        ]),
    );
    plan.refused_saying(
        "needs orchestrator.artifacts.store: s3",
        "downloads: redirect with the directory store",
        spec(&["--set", "orchestrator.artifacts.s3.downloads=redirect"]),
    );
    plan.refused_saying(
        "must be stream or redirect",
        "downloads that is neither stream nor redirect",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.s3.downloads=maybe",
        ]),
    );
    plan.refused_saying(
        "presignTtlSecs must be a whole number from 30 to 3600",
        "a presign lifetime of 29 seconds",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.s3.presignTtlSecs=29",
        ]),
    );
    plan.refused_saying(
        "presignTtlSecs must be a whole number from 30 to 3600",
        "a presign lifetime of 3601 seconds",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.s3.presignTtlSecs=3601",
        ]),
    );
    plan.refused_saying(
        "presignTtlSecs must be a whole number",
        "a presign lifetime that is not whole",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set-json",
            "orchestrator.artifacts.s3.presignTtlSecs=60.5",
        ]),
    );
    plan.refused_saying(
        "presignTtlSecs needs orchestrator.artifacts.store: s3",
        "a presign lifetime with the directory store",
        spec(&["--set", "orchestrator.artifacts.s3.presignTtlSecs=60"]),
    );
    plan.refused_saying(
        "upload.enabled needs orchestrator.artifacts.store: s3",
        "uploads with the directory store (it cannot presign)",
        spec(&[
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=1000",
        ]),
    );
    plan.refused_saying(
        "upload.enabled needs a public endpoint",
        "uploads with no public endpoint (nobody could reach the bucket)",
        spec(&[
            "-f",
            &rf_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=1000",
        ]),
    );
    plan.refused_saying(
        "needs the thread-tools surface",
        "uploads with no thread-tools surface (request_upload is its tool)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=1000",
            "--set",
            "orchestrator.surfaces={agui}",
        ]),
    );
    plan.refused_saying(
        "needs orchestrator.artifacts.upload.maxBytes",
        "uploads with no maxBytes",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
        ]),
    );
    plan.refused_saying(
        "upload.maxBytes must be a whole number from 1 to 5368709120",
        "uploads with maxBytes of zero",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=0",
        ]),
    );
    plan.refused_saying(
        "upload.maxBytes must be a whole number from 1 to 5368709120",
        "uploads with maxBytes over 5 GiB (what one PUT takes)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=5368709121",
            "--set",
            "orchestrator.artifacts.maxPerJobBytes=4294967296",
        ]),
    );
    plan.refused_saying(
        "is more than the most bytes a job keeps",
        "uploads of more than a job keeps (exit 78: such a file could never be kept)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=104857601",
        ]),
    );
    plan.refused_saying(
        "upload.ttlSecs must be a whole number from 30 to 3600",
        "uploads with a slot lifetime of 29 seconds",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=1000",
            "--set",
            "orchestrator.artifacts.upload.ttlSecs=29",
        ]),
    );
    plan.refused_saying(
        "upload.enabled must be true or false",
        "upload.enabled as a string (the string false would be on)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set-string",
            "orchestrator.artifacts.upload.enabled=false",
        ]),
    );
    plan.refused_saying(
        "maxPerJobBytes must be a whole number from 1 to 4294967296",
        "a job limit over 4 GiB",
        spec(&["--set", "orchestrator.artifacts.maxPerJobBytes=4294967297"]),
    );
    plan.refused_saying(
        "maxPerJobBytes must be a whole number from 1 to 4294967296",
        "a job limit of zero",
        spec(&["--set", "orchestrator.artifacts.maxPerJobBytes=0"]),
    );
    plan.accepts(
        "uploads at exactly the job limit (100 MiB by default) render",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.enabled=true",
            "--set",
            "orchestrator.artifacts.upload.maxBytes=104857600",
        ]),
    );
    plan.accepts(
        "a disabled upload's settings are not read (nothing of it is written)",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "orchestrator.artifacts.upload.maxBytes=0",
        ]),
    );
    plan.refuses(
        "the proxy needs the edge's digest: without it the render is refused, as the edge's is",
        spec(&[
            "-f",
            &rf_values,
            "-f",
            &fh_values,
            "--set",
            "edge.image.digest=",
        ]),
    );
    plan.require(spec(&[]));
}

/// The proxy's Caddyfile, whole (`fcaddy_full`).
fn full_caddyfile(render: &str) -> Result<String> {
    let program = r#"$0 == "  Caddyfile: |" { on = 1; next } on { sub(/^    /, ""); print }"#;
    awk_out(program, &doc(render, "ConfigMap", "another-agentic-files"))
}

/// The proxy's Caddyfile with its comments out (`fcaddy`).
fn files_caddyfile(render: &str) -> Result<String> {
    Ok(grep(&["-Ev"], "^\t*#", &full_caddyfile(render)?)?.1)
}

/// Each text is a whole line of the Caddyfile, its indentation aside (no regular expression to
/// escape).
fn fline(render: &str, wants: &[&str]) -> Result<bool> {
    let caddy = files_caddyfile(render)?;
    let program =
        r#"{ sub(/^[ \t]+/, "") } $0 == ENVIRON["WANT"] { f = 1 } END { exit f ? 0 : 1 }"#;
    for want in wants {
        if !awk_env(&[("WANT", want)], program, &caddy)?.0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Exactly `n` lines are that text.
fn fcount(render: &str, want: &str, n: usize) -> Result<bool> {
    let program = r#"{ sub(/^[ \t]+/, "") } $0 == ENVIRON["WANT"] { n++ } END { print n + 0 }"#;
    let printed = awk_env(&[("WANT", want)], program, &files_caddyfile(render)?)?.1;
    Ok(printed.trim() == n.to_string())
}

/// Each text is a whole line (indentation aside) inside the block that the line `opener` opens, up
/// to the `}` at the opener's own indentation (nested blocks count): so a line in the wrong block, or
/// a block emptied, is not found by a line that is somewhere else in the file.
fn fin(render: &str, opener: &str, wants: &[&str]) -> Result<bool> {
    let caddy = files_caddyfile(render)?;
    let program = r#"{ t = $0; sub(/^[ \t]+/, "", t); ind = length($0) - length(t) }
!on && t == ENVIRON["OP"] { on = 1; oi = ind; next }
on && t == "}" && ind == oi { on = 0 }
on && t == ENVIRON["WANT"] { f = 1 }
END { exit f ? 0 : 1 }"#;
    for want in wants {
        if !awk_env(&[("OP", opener), ("WANT", want)], program, &caddy)?.0 {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The Caddyfile of the render is `tests/golden/<name>` (or, with `UPDATE_GOLDEN` set, becomes it).
fn golden_files(render: &str, name: &str) -> Result<bool> {
    let full = full_caddyfile(render)?;
    let golden = root().join("deploy/chart/tests/golden").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| !v.is_empty()) {
        return Ok(std::fs::write(golden, full).is_ok());
    }
    Ok(std::fs::read(golden).is_ok_and(|bytes| bytes == full.as_bytes()))
}

/// The line follows the opener in values.yaml, within three lines.
fn values_has(values: &str, opener: &str, line: &str) -> Result<bool> {
    let values = std::fs::read_to_string(values).context("read values.yaml")?;
    let after = grep(&["-A3"], opener, &values)?.1;
    Ok(grep(&["-qxF"], line, &after)?.0)
}

/// A host of 63, 63, 63 and `last` characters.
fn long_host(last: usize) -> String {
    let l63 = "b".repeat(63);
    format!("rustfs.ingress.host={l63}.{l63}.{l63}.{}", "c".repeat(last))
}

fn two_ingresses(render: &str) -> Result<bool> {
    Ok(count(render, "^kind: Ingress$", 2)? && count(render, "^  ingressClassName: traefik$", 2)?)
}

fn app_ingress_kept(render: &str) -> Result<bool> {
    let app = doc(render, "Ingress", "another-agentic");
    Ok(has(&app, "name: another-agentic-edge$")?
        && has(&app, r#"^    - host: "agentic.servers.segning.pro"$"#)?)
}

/// The proxy runs the edge's image, by tag and digest.
fn same_image(render: &str) -> Result<bool> {
    let edge = images(&doc(render, "Deployment", "another-agentic-edge"));
    let files = images(&doc(render, "Deployment", "another-agentic-files"));
    Ok(!edge.is_empty() && edge == files && has(&files, r#":[^:@]+@sha256:[0-9a-f]{64}"?$"#)?)
}

fn tcp_probes_only(proxy: &str) -> Result<bool> {
    Ok(all_in(
        proxy,
        &[
            "startupProbe:$",
            "livenessProbe:$",
            "readinessProbe:$",
            "tcpSocket:$",
        ],
    )? && lacks(proxy, "httpGet|exec:")?)
}

fn object_counts(render: &str) -> Result<bool> {
    Ok(count(render, "^kind: Deployment$", 6)?
        && count(render, "^kind: NetworkPolicy$", 7)?
        && count(render, "^kind: ExternalSecret$", 5)?
        && lacks(render, "^kind: Secret$")?)
}

/// The artifact keys are the only route.
fn route_matcher(render: &str) -> Result<bool> {
    Ok(fin(
        render,
        "@artifact {",
        &[
            "vars_regexp {http.request.uri.path} ^/artifacts/threads/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/[0-9a-f]{64}$",
        ],
    )? && fline(render, &["handle @artifact {"])?)
}

/// Helm 4 ends a rendered document with a blank line, which is not part of the Caddyfile: the last
/// handle is the last non-blank line, as it was under Helm 3 (ADR 0105).
fn last_handle_404(render: &str) -> Result<bool> {
    let shown = grep(&["-v"], "^[[:space:]]*$", &files_caddyfile(render)?)?.1;
    let lines: Vec<&str> = shown.lines().collect();
    let tail: String = lines[lines.len().saturating_sub(4)..]
        .iter()
        .map(|line| format!("{} ", line.replace('\t', "")))
        .collect();
    Ok(grep(&["-Fq"], r#"handle { respond "not found" 404 } } "#, &tail)?.0)
}

fn one_upstream(render: &str) -> Result<bool> {
    let caddy = files_caddyfile(render)?;
    Ok(count(&caddy, "^[[:space:]]*reverse_proxy ", 1)?
        && fline(
            render,
            &["reverse_proxy another-agentic-rustfs.another-agentic-system.svc:9000 {"],
        )?)
}

fn no_put(render: &str) -> Result<bool> {
    let caddy = files_caddyfile(render)?;
    Ok(fline(render, &["@method not method GET HEAD OPTIONS"])?
        && lacks(&caddy, "PUT|@put|@toolarge|Content-Length")?
        && fcount(render, "max_size 1", 1)?
        && count(&caddy, "^[[:space:]]*max_size ", 1)?)
}

fn read_limited(render: &str) -> Result<bool> {
    Ok(fline(render, &["@read method GET HEAD"])?
        && fin(render, "request_body @read {", &["max_size 1"])?)
}

fn no_proxy_in_options(render: &str) -> Result<bool> {
    Ok(!fin(
        render,
        "handle @options {",
        &["reverse_proxy another-agentic-rustfs.another-agentic-system.svc:9000 {"],
    )?)
}

fn hardening_everywhere(render: &str) -> Result<bool> {
    Ok(fin(
        render,
        "(hardening) {",
        &[
            ">X-Content-Type-Options nosniff",
            r#">Content-Security-Policy "default-src 'none'; sandbox""#,
            ">Referrer-Policy no-referrer",
            "-Server",
            "-Via",
            "defer",
        ],
    )? && fcount(render, "import hardening", 2)?
        && fin(
            render,
            "handle_errors {",
            &[
                "import hardening",
                r#"respond "{err.status_code} {err.status_text}""#,
            ],
        )?)
}

fn no_forwarding(render: &str) -> Result<bool> {
    Ok(fin(render, "transport http {", &["compression off"])?
        && fin(
            render,
            "reverse_proxy another-agentic-rustfs.another-agentic-system.svc:9000 {",
            &[
                "header_up -X-Forwarded-Host",
                "header_up -X-Forwarded-Proto",
                "header_up -X-Forwarded-Port",
                "header_up -X-Forwarded-Server",
                "header_up -Forwarded",
                "header_up -X-Real-Ip",
                "header_up -Cookie",
                "header_up -Via",
            ],
        )?)
}

fn strange_query(render: &str) -> Result<bool> {
    let caddy = files_caddyfile(render)?;
    if !fline(
        render,
        &[r#"respond @strange "a signed URL is required" 403"#],
    )? {
        return Ok(false);
    }
    let lines = grep(
        &["-E"],
        r"^[[:space:]]*@strange not vars_regexp \{query\} \^",
        &caddy,
    )?
    .1;
    Ok(grep(
        &["-Fq"],
        "X-Amz-(Algorithm|Credential|Date|Expires|SignedHeaders|Signature|Security-Token)|response-(content-disposition|content-type|cache-control)",
        &lines,
    )?
    .0)
}

fn log_without_query(render: &str) -> Result<bool> {
    Ok(fcount(render, "import no_query", 2)?
        && fline(
            render,
            &[
                r#"request>uri regexp \?.* """#,
                "request>headers>Referer delete",
                "format filter {",
                "wrap json",
                "output stdout",
            ],
        )?
        && lacks(
            &files_caddyfile(render)?,
            r"format (json|console|transform)|log_credentials|query \{",
        )?)
}

fn rustfs_admits_proxy(policy: &str) -> Result<bool> {
    Ok(all_in(
        policy,
        &[
            "component: orchestrator$",
            "component: rustfs-bucket$",
            "component: files$",
            "port: 9000$",
        ],
    )? && lacks(policy, "component: (edge|web|oauth2-proxy|chat|browser)$")?
        && lacks(policy, "ipBlock|namespaceSelector")?)
}

fn proxy_from_controller(policy: &str) -> Result<bool> {
    Ok(all_in(
        policy,
        &[
            "^    - ports:$",
            "port: 8080$",
            "^      from:$",
            "kubernetes.io/metadata.name: traefik$",
        ],
    )? && lacks(policy, r"ipBlock|podSelector: \{\}")?)
}

fn proxy_out_narrow(policy: &str) -> Result<bool> {
    Ok(all_in(
        policy,
        &[
            "^    - Egress$",
            "port: 53$",
            "component: rustfs$",
            "port: 9000$",
        ],
    )? && lacks(
        policy,
        "ipBlock|port: 443|component: (orchestrator|edge|web|chat|oauth2-proxy)$",
    )?)
}

fn proxy_without_policies(render: &str) -> Result<bool> {
    Ok(lacks(render, "^kind: NetworkPolicy$")? && has(render, "name: another-agentic-files$")?)
}

fn cors_origin_count(render: &str) -> Result<bool> {
    let caddy = files_caddyfile(render)?;
    Ok(count(
        &caddy,
        "^[[:space:]]*header (@origin[0-9]+ )?Access-Control-Allow-Origin ",
        4,
    )? && lacks(
        &caddy,
        r#"Allow-Origin ("?\*|.*\{http)|\{http\.request\.header\.Origin|header_regexp"#,
    )?)
}

fn cors_never_put(render: &str) -> Result<bool> {
    Ok(fline(
        render,
        &[
            r#"header Access-Control-Allow-Methods "GET, HEAD, OPTIONS""#,
            r#"header Access-Control-Allow-Headers "DPoP, Range""#,
        ],
    )? && lacks(
        &files_caddyfile(render)?,
        "Allow-Methods.*PUT|^[[:space:]]+header( @[a-z0-9]+)? Access-Control-Allow-Credentials",
    )?)
}

fn cors_without_put(render: &str) -> Result<bool> {
    Ok(fline(render, &["header Origin https://a.example"])?
        && lacks(&files_caddyfile(render)?, "PUT|@put|@toolarge")?)
}

fn other_server_endpoint(render: &str) -> Result<bool> {
    let cfg = config_of(render, "config.yaml");
    Ok(all_in(
        &cfg,
        &[
            r#"^    publicEndpoint: "https://files\.example\.org"$"#,
            "^    maxBytes: 1000$",
        ],
    )? && lacks(render, "another-agentic-files|files-host")?)
}
