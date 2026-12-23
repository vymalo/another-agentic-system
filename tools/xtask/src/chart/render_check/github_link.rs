//! The GitHub link (`orchestrator.links.github`).

use super::text::{
    all_in, awk_out, config_of, doc, has, lacks, literal_secret_env, plain_secret_in_config, read,
};
use super::{Chart, Plan};
use super::{again, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let lg_values = file("tests/links-github.values.yaml");
    let lg_multi: [&str; 12] = [
        "--set",
        "orchestrator.artifacts.store=s3",
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.replicas=2",
        "--set",
        "auth.browser.enabled=false",
    ];
    plan.require(spec(&[]));
    plan.check("links off (default): no links key, no property, file or mount of it anywhere in the render", spec(&[]), |out| Ok(lacks(out, "links-github|^links:|leaseRateLimit")? && lacks(out, "github_app")?));
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.links.github.enabled is false by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "false",
                    &awk_out(
                        "/^  links:/{m=1} m && /^      enabled:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &lg_values]));
    plan.check("links on, one replica: client id, secret as a { file } reference, redirect address, backend memory", spec(&["-f", &lg_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^links:$", r#"^    clientId: "Iv1.example"$"#, r#"^    clientSecret: \{ file: /run/secrets/orchestrator/links-github-client-secret \}$"#, r#"^      - "https://app.example.org/link/github"$"#, "^      backend: memory$"]) });
    plan.check("links on: no URL, number or redis key is written while unset (the orchestrator's defaults stand)", spec(&["-f", &lg_values]), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "^    (webUrl|apiUrl|leaseTtlSecs|leaseRenewMaxSecs|leaseRatePerMinute):|redis:") });
    plan.check(
        "links on: every secret key of the configuration is still a reference",
        spec(&["-f", &lg_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check("links on: the client secret is read from its AWS property as a file of the orchestrator's Secret", spec(&["-f", &lg_values]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator"); all_in(sec, &["^    - secretKey: links-github-client-secret$", "^        property: github_app_client_secret$"]) });
    plan.check(
        "links on: the orchestrator mounts it as a file",
        spec(&["-f", &lg_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^              - key: links-github-client-secret$",
                    "^                path: links-github-client-secret$",
                ],
            )
        },
    );
    plan.check(
        "links on: no secret-named environment variable has a literal value",
        spec(&["-f", &lg_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.require(spec(&[&["-f", &lg_values][..], &lg_multi[..]].concat()));
    plan.check(
        "links on, two replicas: the backend is postgres",
        spec(&[&["-f", &lg_values][..], &lg_multi[..]].concat()),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^      backend: postgres$")
        },
    );
    plan.check(
        "links on, two replicas: no redis key",
        spec(&[&["-f", &lg_values][..], &lg_multi[..]].concat()),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "redis:")
        },
    );
    plan.refuses(
        "refused: links on, two replicas, backend set to memory",
        spec(
            &[
                &["-f", &lg_values][..],
                &lg_multi[..],
                &[
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.backend=memory",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "backend memory needs orchestrator.replicas 1",
        "links on, two replicas, backend memory: the message says why",
        spec(
            &[
                &["-f", &lg_values][..],
                &lg_multi[..],
                &[
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.backend=memory",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.require(spec(&[
        "-f",
        &lg_values,
        "--set",
        "orchestrator.links.github.leaseRateLimit.backend=postgres",
    ]));
    plan.check(
        "links on, one replica, backend set to postgres: the value wins",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.backend=postgres",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^      backend: postgres$")
        },
    );
    plan.require(spec(&[
        "-f",
        &lg_values,
        "--set",
        "orchestrator.links.github.leaseRateLimit.backend=redis",
        "--set",
        "orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url",
        "--set",
        "orchestrator.links.github.leaseRateLimit.redis.prefix=lease:",
        "--set",
        "orchestrator.links.github.leaseRateLimit.redis.cluster=true",
    ]));
    plan.check("links on, redis: the URL is a { file } reference, with cluster and prefix", spec(&["-f", &lg_values, "--set", "orchestrator.links.github.leaseRateLimit.backend=redis", "--set", "orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url", "--set", "orchestrator.links.github.leaseRateLimit.redis.prefix=lease:", "--set", "orchestrator.links.github.leaseRateLimit.redis.cluster=true"]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^      backend: redis$", r#"^        url: \{ file: /run/secrets/orchestrator/links-github-lease-redis-url \}$"#, "^        cluster: true$", r#"^        prefix: "lease:"$"#]) });
    plan.check(
        "links on, redis: the URL is read from its AWS property",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.backend=redis",
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url",
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.prefix=lease:",
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.cluster=true",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^    - secretKey: links-github-lease-redis-url$",
                    "^        property: lease_redis_url$",
                ],
            )
        },
    );
    plan.require(spec(&["-f", &lg_values, "--set", "orchestrator.links.github.webUrl=https://ghe.example.org", "--set", "orchestrator.links.github.apiUrl=https://ghe.example.org/api/v3", "--set", "orchestrator.links.github.leaseTtlSecs=900", "--set", "orchestrator.links.github.leaseRenewMaxSecs=0", "--set", "orchestrator.links.github.leaseRatePerMinute=60", "--set-json", r#"orchestrator.links.github.redirectUris=["https://a.example.org/x","http://127.0.0.1:4455/cb","http://[::1]:4455/cb"]"#]));
    plan.check("links on, every key set: the URLs and numbers are written as given", spec(&["-f", &lg_values, "--set", "orchestrator.links.github.webUrl=https://ghe.example.org", "--set", "orchestrator.links.github.apiUrl=https://ghe.example.org/api/v3", "--set", "orchestrator.links.github.leaseTtlSecs=900", "--set", "orchestrator.links.github.leaseRenewMaxSecs=0", "--set", "orchestrator.links.github.leaseRatePerMinute=60", "--set-json", r#"orchestrator.links.github.redirectUris=["https://a.example.org/x","http://127.0.0.1:4455/cb","http://[::1]:4455/cb"]"#]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &[r#"^    webUrl: "https://ghe.example.org"$"#, r#"^    apiUrl: "https://ghe.example.org/api/v3"$"#, "^    leaseTtlSecs: 900$", "^    leaseRenewMaxSecs: 0$", "^    leaseRatePerMinute: 60$", r#"^      - "http://127.0.0.1:4455/cb"$"#, r#"^      - "http://\[::1\]:4455/cb"$"#]) });
    plan.require(spec(&[]));
    plan.runs(
        "links: turning it off again gives back the default render, byte for byte",
        vec![spec(&[]), again(spec(&[]))],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: links on without the secrets section",
        spec(&[
            "--set",
            "orchestrator.links.github.enabled=true",
            "--set",
            "orchestrator.links.github.clientId=x",
            "--set",
            "orchestrator.links.github.clientSecretProperty=p",
            "--set-json",
            r#"orchestrator.links.github.redirectUris=["https://a.example.org/x"]"#,
        ]),
    );
    plan.refuses(
        "refused: links.github.enabled as a string",
        spec(&[
            "-f",
            &lg_values,
            "--set-string",
            "orchestrator.links.github.enabled=true",
        ]),
    );
    plan.refuses(
        "refused: links with no client id",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.clientId=",
        ]),
    );
    plan.refuses(
        "refused: links with a client id that has a space",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.clientId=a b",
        ]),
    );
    plan.refuses(
        "refused: links with no client secret property",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.clientSecretProperty=",
        ]),
    );
    plan.accepts(
        "links with ExternalSecrets off needs no property name",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "externalSecrets.enabled=false",
            "--set",
            "orchestrator.links.github.clientSecretProperty=",
        ]),
    );
    plan.refuses(
        "refused: links with no redirect address",
        spec(&[
            "-f",
            &lg_values,
            "--set-json",
            "orchestrator.links.github.redirectUris=[]",
        ]),
    );
    plan.refuses("refused: links with nine redirect addresses", spec(&["-f", &lg_values, "--set-json", r#"orchestrator.links.github.redirectUris=["https://a.example.org/1","https://a.example.org/2","https://a.example.org/3","https://a.example.org/4","https://a.example.org/5","https://a.example.org/6","https://a.example.org/7","https://a.example.org/8","https://a.example.org/9"]"#]));
    plan.refuses(
        "refused: links with a plain http redirect address",
        spec(&[
            "-f",
            &lg_values,
            "--set-json",
            r#"orchestrator.links.github.redirectUris=["http://app.example.org/x"]"#,
        ]),
    );
    plan.refuses(
        "refused: links with a loopback redirect address and no port",
        spec(&[
            "-f",
            &lg_values,
            "--set-json",
            r#"orchestrator.links.github.redirectUris=["http://127.0.0.1/x"]"#,
        ]),
    );
    plan.refuses(
        "refused: links with a redirect address that has a fragment",
        spec(&[
            "-f",
            &lg_values,
            "--set-json",
            r#"orchestrator.links.github.redirectUris=["https://a.example.org/x#f"]"#,
        ]),
    );
    plan.refuses(
        "refused: links with a redirect address that has credentials",
        spec(&[
            "-f",
            &lg_values,
            "--set-json",
            r#"orchestrator.links.github.redirectUris=["https://u:p@a.example.org/x"]"#,
        ]),
    );
    plan.refuses("refused: links with a redirect address listed twice", spec(&["-f", &lg_values, "--set-json", r#"orchestrator.links.github.redirectUris=["https://a.example.org/x","https://a.example.org/x"]"#]));
    plan.refuses(
        "refused: links with a web URL with a trailing slash",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.webUrl=https://ghe.example.org/",
        ]),
    );
    plan.refuses(
        "refused: links with an API URL that is not http or https",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.apiUrl=ftp://ghe.example.org",
        ]),
    );
    plan.refuses(
        "refused: links with a web URL that has a query",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.webUrl=https://ghe.example.org?a=b",
        ]),
    );
    plan.refuses(
        "refused: links with a lease lifetime under 60",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseTtlSecs=59",
        ]),
    );
    plan.refuses(
        "refused: links with a lease lifetime over 3600",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseTtlSecs=3601",
        ]),
    );
    plan.refuses(
        "refused: links with a renewal window over 86400",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRenewMaxSecs=86401",
        ]),
    );
    plan.refuses(
        "refused: links with a lease rate of 0",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRatePerMinute=0",
        ]),
    );
    plan.refuses(
        "refused: links with a lease rate over 600",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRatePerMinute=601",
        ]),
    );
    plan.refuses(
        "refused: links with a lease rate that is not whole",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRatePerMinute=1.5",
        ]),
    );
    plan.refuses(
        "refused: links with a backend that is not memory, postgres or redis",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.backend=etcd",
        ]),
    );
    plan.refuses(
        "refused: links with backend redis and no URL property",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.backend=redis",
        ]),
    );
    plan.refuses(
        "refused: links with a redis URL property and a backend that is not redis",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.urlProperty=p",
        ]),
    );
    plan.refuses(
        "refused: links with a redis prefix that has a space",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.backend=redis",
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.urlProperty=p",
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.prefix=a b",
        ]),
    );
}
