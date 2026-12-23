//! The lease Redis CA and the `person` section.

use super::text::{
    all_in, awk_out, config_of, doc, lacks, literal_secret_env, plain_secret_in_config, read,
};
use super::{Chart, Plan};
use super::{again, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let lg_values = file("tests/links-github.values.yaml");
    let person_values = file("tests/person.values.yaml");
    let lg_redis: [&str; 4] = [
        "--set",
        "orchestrator.links.github.leaseRateLimit.backend=redis",
        "--set",
        "orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url",
    ];
    plan.require(spec(&["-f", &lg_values]));
    plan.check(
        "lease Redis CA off: no volume or mount of it",
        spec(&["-f", &lg_values]),
        |out| lacks(out, "lease-redis-ca"),
    );
    plan.require(spec(
        &[
            &["-f", &lg_values][..],
            &lg_redis[..],
            &[
                "--set",
                "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca",
            ][..],
        ]
        .concat(),
    ));
    plan.check(
        "lease Redis CA on: caFile in the redis section, from the mounted ConfigMap key",
        spec(
            &[
                &["-f", &lg_values][..],
                &lg_redis[..],
                &[
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca",
                ][..],
            ]
            .concat(),
        ),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[r#"^        caFile: "/run/secrets/lease-redis-ca/ca.pem"$"#],
            )
        },
    );
    plan.check(
        "lease Redis CA on: the ConfigMap is mounted read-only at that directory",
        spec(
            &[
                &["-f", &lg_values][..],
                &lg_redis[..],
                &[
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca",
                ][..],
            ]
            .concat(),
        ),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^            - name: lease-redis-ca$",
                    "^              mountPath: /run/secrets/lease-redis-ca$",
                    r#"^            name: "redis-ca"$"#,
                    r#"^              - key: "ca.pem"$"#,
                ],
            )
        },
    );
    plan.require(spec(&[&["-f", &lg_values][..], &lg_redis[..]].concat()));
    plan.check(
        "lease Redis CA unset with redis: no caFile",
        spec(&[&["-f", &lg_values][..], &lg_redis[..]].concat()),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "caFile")
        },
    );
    plan.refuses(
        "refused: lease Redis CA with a backend that is not redis",
        spec(&[
            "-f",
            &lg_values,
            "--set",
            "orchestrator.links.github.leaseRateLimit.backend=postgres",
            "--set",
            "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca",
        ]),
    );
    plan.refuses(
        "refused: lease Redis CA with a bad ConfigMap name",
        spec(
            &[
                &["-f", &lg_values][..],
                &lg_redis[..],
                &[
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=Bad Name",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refuses(
        "refused: lease Redis CA with a key that has a slash",
        spec(
            &[
                &["-f", &lg_values][..],
                &lg_redis[..],
                &[
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=redis-ca",
                    "--set",
                    "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.key=a/b",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.require(spec(&[]));
    plan.check(
        "person off (default): no person key, property, file or mount of it",
        spec(&[]),
        |out| lacks(out, "person-(subject|signing|lease)|^person:"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.person.enabled is false by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    "false",
                    &awk_out(
                        "/^  person:/{m=1} m && /^    enabled:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &lg_values, "-f", &person_values]));
    plan.check("person on: issuer is the thread-tools URL, the subject key and each signing key are { file } references", spec(&["-f", &lg_values, "-f", &person_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^person:$", r#"^  issuer: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8080"$"#, r#"^  subjectKey: \{ file: /run/secrets/orchestrator/person-subject-key \}$"#, r#"^    current: "k1"$"#, r#"^        key: \{ file: /run/secrets/orchestrator/person-signing-k1 \}$"#, r#"^        key: \{ file: /run/secrets/orchestrator/person-signing-k0 \}$"#]) });
    plan.check(
        "person on: the agent's claims and lease key file; an agent with neither is an empty map",
        spec(&["-f", &lg_values, "-f", &person_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^    "coder":$"#,
                    r#"^        - "github"$"#,
                    r#"^      leaseKey: \{ file: /run/secrets/orchestrator/person-lease-coder \}$"#,
                    r#"^    "chat": \{\}$"#,
                ],
            )
        },
    );
    plan.check(
        "person on: no assertionTtlSecs while unset",
        spec(&["-f", &lg_values, "-f", &person_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "assertionTtlSecs")
        },
    );
    plan.check(
        "person on: every secret key of the configuration is still a reference",
        spec(&["-f", &lg_values, "-f", &person_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "person on: each key is read from its AWS property",
        spec(&["-f", &lg_values, "-f", &person_values]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^    - secretKey: person-subject-key$",
                    "^        property: person_subject_key$",
                    "^    - secretKey: person-signing-k1$",
                    "^        property: person_signing_k1$",
                    "^    - secretKey: person-signing-k0$",
                    "^    - secretKey: person-lease-coder$",
                    "^        property: person_lease_coder$",
                ],
            )
        },
    );
    plan.check(
        "person on: the orchestrator mounts each key as a file",
        spec(&["-f", &lg_values, "-f", &person_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            all_in(
                sec,
                &[
                    "^              - key: person-subject-key$",
                    "^              - key: person-signing-k1$",
                    "^              - key: person-lease-coder$",
                ],
            )
        },
    );
    plan.check(
        "person on: no secret-named environment variable has a literal value",
        spec(&["-f", &lg_values, "-f", &person_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.require(spec(&[
        "-f",
        &lg_values,
        "-f",
        &person_values,
        "--set",
        "orchestrator.person.issuer=https://beacon.example.org",
        "--set",
        "orchestrator.person.assertionTtlSecs=600",
    ]));
    plan.check(
        "person on, issuer and lifetime set: written as given",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set",
            "orchestrator.person.issuer=https://beacon.example.org",
            "--set",
            "orchestrator.person.assertionTtlSecs=600",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^  issuer: "https://beacon.example.org"$"#,
                    "^  assertionTtlSecs: 600$",
                ],
            )
        },
    );
    plan.require(spec(&[]));
    plan.runs(
        "person: turning it off again gives back the default render, byte for byte",
        vec![spec(&[]), again(spec(&[]))],
        |r| Ok(r[0].out == r[1].out),
    );
    plan.refuses(
        "refused: person on without the subject key property",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set",
            "orchestrator.person.subjectKeyProperty=",
        ]),
    );
    plan.refuses(
        "refused: person on without ExternalSecrets",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set",
            "externalSecrets.enabled=false",
        ]),
    );
    plan.refuses(
        "refused: person.enabled as a string",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-string",
            "orchestrator.person.enabled=true",
        ]),
    );
    plan.refuses(
        "refused: person with no signing key",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            "orchestrator.person.signing.keys=[]",
            "--set",
            "orchestrator.person.signing.current=k1",
        ]),
    );
    plan.refuses(
        "refused: person with a current key that is not listed",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set",
            "orchestrator.person.signing.current=nope",
        ]),
    );
    plan.refuses("refused: person with a signing key id listed twice", spec(&["-f", &lg_values, "-f", &person_values, "--set-json", r#"orchestrator.person.signing.keys=[{"id":"k1","property":"a"},{"id":"k1","property":"b"}]"#]));
    plan.refuses(
        "refused: person with a signing key id that has a space",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            r#"orchestrator.person.signing.keys=[{"id":"k 1","property":"a"}]"#,
            "--set",
            "orchestrator.person.signing.current=k 1",
        ]),
    );
    plan.refuses(
        "refused: person with a signing key and no property",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            r#"orchestrator.person.signing.keys=[{"id":"k1"}]"#,
        ]),
    );
    plan.refuses(
        "refused: person with a lifetime under 60",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set",
            "orchestrator.person.assertionTtlSecs=59",
        ]),
    );
    plan.refuses(
        "refused: person with an issuer with a trailing slash",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set",
            "orchestrator.person.issuer=https://beacon.example.org/",
        ]),
    );
    plan.refuses(
        "refused: person with a claim that is not github",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            r#"orchestrator.person.agents.coder.claims=["email"]"#,
        ]),
    );
    plan.refuses(
        "refused: person with a claim listed twice",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            r#"orchestrator.person.agents.coder.claims=["github","github"]"#,
        ]),
    );
    plan.refuses(
        "refused: person naming an agent that is not one of the chart's agents (Q204)",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            r#"orchestrator.person.agents={"ghost":{}}"#,
        ]),
    );
    plan.refused_says(
        "is not one of the chart's agents (coder, chat)",
        "person naming an unknown agent: the message names the agent ids",
        spec(&[
            "-f",
            &lg_values,
            "-f",
            &person_values,
            "--set-json",
            r#"orchestrator.person.agents={"ghost":{}}"#,
        ]),
    );
    plan.refuses(
        "refused: person with a lease key and no links.github",
        spec(&[
            "-f",
            &person_values,
            "--set",
            "orchestrator.userSecrets.enabled=true",
        ]),
    );
}
