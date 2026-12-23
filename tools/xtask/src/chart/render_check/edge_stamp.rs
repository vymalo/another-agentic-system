//! The edge's identity stamp (`auth.mode`), its NetworkPolicy and the agent verify.

use anyhow::Result;

use super::policy::{agent_rule_all, agent_rule_lacks, api_rule_has, api_rule_lacks, same_objects};
use super::text::{all_in, awk_out, config_of, doc, has, lacks, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let bff_values = file("tests/bff-only.values.yaml");
    let edge_values = file("tests/edge-stamp.values.yaml");
    let verify_on: [&str; 8] = [
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "orchestrator.agentListener.verify.enabled=true",
        "--set",
        "orchestrator.agentListener.verify.redisUrlSecret.name=idp-redis",
        "--set",
        "orchestrator.agentListener.verify.idpKeys[0]=KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc",
    ];
    // Default, the ConfigMap's header and its `auth` section are tests/golden/auth-default.yaml, byte for byte: the text of the chart before
    // `auth.mode` was a value, so the default render and the orchestrator's `checksum/config` do not move (with UPDATE_GOLDEN=1 it becomes the
    // golden instead). An edge mode writes the default role and needs the agents' listener; what the orchestrator refuses at start is refused
    // at render. `auth.edge` (`trustedPeers`) is gone: the network decides who reaches the port that reads the stamp.
    plan.require(spec(&[]));
    {
        let auth_golden = file("tests/golden/auth-default.yaml");
        plan.check("edge stamp off by default: the ConfigMap's header and auth section are the golden's, byte for byte (tests/golden/auth-default.yaml)", spec(&[]), move |out| golden_auth(out, &auth_golden, update_golden(std::env::var_os("UPDATE_GOLDEN"))));
    }
    {
        let values = file("values.yaml");
        plan.plain("edge stamp off by default: values.yaml says auth.mode jwt, no auth.edge, no default role", move || { let values = read(&values)?; Ok(has(&values, "^  mode: jwt$")? && lacks(&awk_out("/^auth:/ { a = 1; next } a && /^[^ #]/ { a = 0 } a", &values)?, "^  edge:")? && has(&values, "^  defaultRole: null$")?) });
    }
    plan.check(
        "edge stamp off by default: no auth.edge key",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  edge:$")
        },
    );
    // An edge mode needs this chart's edge off (the Caddy edge passes a client's `x-edge-*` headers through): the cases below are the
    // BFF-only shape (tests/bff-only.values.yaml: the web and the edge off, `userClaim: sub`) turned into an edge deployment
    // (tests/edge-stamp.values.yaml: the agents' listener on, the platform's edge the only caller, no BFF).
    plan.require(spec(&[
        "-f",
        &bff_values,
        "-f",
        &edge_values,
        "--set",
        "auth.mode=jwt_or_edge",
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "auth.defaultRole=user",
    ]));
    plan.check(
        "auth.mode jwt_or_edge: auth.mode is jwt_or_edge",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^  mode: jwt_or_edge$")
        },
    );
    plan.check(
        "auth.mode jwt_or_edge: the token is still read (auth.jwt, userClaim sub)",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(cfg, &["^  jwt:$", r#"^    userClaim: "sub"$"#])
        },
    );
    plan.check(
        "auth.mode jwt_or_edge: no auth.edge (the trusted peers are gone)",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  edge:$|trustedPeers")
        },
    );
    plan.check(
        "auth.mode jwt_or_edge: defaultRole is the role named",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^  defaultRole: "user"$"#)
        },
    );
    plan.check(
        "auth.mode jwt_or_edge: the agents' listener is in the configuration",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["^  agentListener:$", r#"^    listen: "0\.0\.0\.0:8082"$"#],
            )
        },
    );
    plan.check(
        "auth.mode jwt_or_edge: the ConfigMap's header says auth.mode and defaultRole are values",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            has(
                &doc(out, "ConfigMap", "another-agentic-orchestrator"),
                r#"^# .auth\.mode. and .defaultRole. are values \(ADR 0119\)\.$"#,
            )
        },
    );
    plan.check(
        "auth.mode jwt_or_edge: the header no longer says they are not values",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            lacks(
                &doc(out, "ConfigMap", "another-agentic-orchestrator"),
                "are written here and are not values",
            )
        },
    );
    plan.require(spec(&[
        "-f",
        &bff_values,
        "-f",
        &edge_values,
        "--set",
        "auth.mode=edge",
        "--set",
        "orchestrator.agentListener.enabled=true",
        "--set",
        "auth.defaultRole=user",
    ]));
    plan.check(
        "auth.mode edge: auth.mode is edge",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^  mode: edge$")
        },
    );
    plan.check(
        "auth.mode edge: no auth.jwt (the orchestrator refuses a section that does nothing)",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  jwt:$")
        },
    );
    plan.check(
        "auth.mode edge: no auth.edge",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^  edge:$|trustedPeers")
        },
    );
    // Without the thread tools there is no agent to keep off the API port, and no listener is needed.
    plan.accepts(
        "auth.mode edge without the thread tools needs no agents' listener",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=edge",
            "--set",
            "auth.defaultRole=user",
            "--set",
            "orchestrator.surfaces={agui}",
            "--set",
            "orchestrator.agentListener.enabled=false",
        ]),
    );
    plan.refused_says(
        "auth.mode jwt_or_edge needs edge.enabled: false: this chart's Caddy edge does not strip",
        "edge stamp: jwt_or_edge with this chart's edge on",
        spec(&[
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "auth.userClaim=sub",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
    );
    plan.refused_says(
        "auth.mode edge needs edge.enabled: false: this chart's Caddy edge does not strip",
        "edge stamp: edge with this chart's edge on",
        spec(&[
            "--set",
            "auth.mode=edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=user",
        ]),
    );
    plan.refused_says("auth.mode edge needs orchestrator.agentListener.enabled: true while the thread-tools surface is mounted", "edge stamp: auth.mode edge with the agents on the API port", spec(&["-f", &bff_values, "-f", &edge_values, "--set", "auth.mode=edge", "--set", "orchestrator.agentListener.enabled=false"]));
    plan.refused_says("auth.mode jwt_or_edge needs orchestrator.agentListener.enabled: true while the thread-tools surface is mounted", "edge stamp: auth.mode jwt_or_edge with the agents on the API port", spec(&["-f", &bff_values, "-f", &edge_values, "--set", "orchestrator.agentListener.enabled=false", "--set", "auth.mode=jwt_or_edge", "--set", "auth.defaultRole=user"]));
    plan.refused_says(
        r#"auth.defaultRole: "admin" holds admin"#,
        "edge stamp: a default role that holds admin, with an edge mode",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.defaultRole=admin",
        ]),
    );
    plan.refused_says(
        r#"auth.defaultRole: "admin" holds admin"#,
        "edge stamp: a default role that holds admin, with jwt",
        spec(&["--set", "auth.defaultRole=admin"]),
    );
    plan.refused_says(
        r#"auth.defaultRole: "nobody" is not a role of auth.roles"#,
        "edge stamp: a default role auth.roles does not name",
        spec(&["--set", "auth.defaultRole=nobody"]),
    );
    plan.refused_says(
        "auth.defaultRole must be null or the name of a role",
        "edge stamp: an empty default role",
        spec(&["--set-string", "auth.defaultRole="]),
    );
    plan.refused_says(
        "auth.mode must be jwt, jwt_or_edge or edge, got proxy_header",
        "edge stamp: a header mode",
        spec(&["--set", "auth.mode=proxy_header"]),
    );
    plan.refused_says(
        "auth.mode must be jwt, jwt_or_edge or edge, got internal",
        "edge stamp: the development mode",
        spec(&["--set", "auth.mode=internal"]),
    );
    plan.refused_says(
        "auth.edge is gone (auth.edge.trustedPeers, ADR 0122)",
        "edge stamp: the trusted peers of before, with jwt",
        spec(&["--set", "auth.edge.trustedPeers={10.42.0.0/16}"]),
    );
    plan.refused_says(
        "auth.edge is gone (auth.edge.trustedPeers, ADR 0122)",
        "edge stamp: the trusted peers of before, with an edge mode",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "auth.edge.trustedPeers={10.42.0.0/16}",
        ]),
    );
    plan.refused_says(
        "auth.mode jwt_or_edge needs auth.userClaim: sub",
        "edge stamp: jwt_or_edge with the e-mail as the user",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.userClaim=email",
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "orchestrator.agentListener.enabled=true",
        ]),
    );
    // api_rule / agent_rule: the orchestrator's NetworkPolicy from its `ingress:` to the API port's line, and from there to the agents' port's.
    // same_objects <golden>: the orchestrator's Service and policies of the last render are the golden's, line for line, blank lines aside (helm
    // versions differ on the blank line that ends a document).
    // The orchestrator trusts the stamp from the network alone, so an edge mode renders only with the policy on, the edge's pods as the
    // API port's only peers, and every agent on the agents' port. The good case is tests/golden/edge-stamp.yaml, byte for byte.
    plan.require(spec(&["-f", &bff_values, "-f", &edge_values]));
    plan.check(
        "edge policy: the API port admits the platform's edge alone",
        spec(&["-f", &bff_values, "-f", &edge_values]),
        |out| api_rule_has(out, r#"kubernetes.io/metadata.name: "platform-edge""#),
    );
    plan.check(
        "edge policy: no BFF, no agent and no other pod on the API port",
        spec(&["-f", &bff_values, "-f", &edge_values]),
        |out| {
            api_rule_lacks(
                out,
                "name: bff|platform-agents|component: (chat|browser|agent)$|name: coder",
            )
        },
    );
    plan.check(
        "edge policy: the agents' port admits the agents",
        spec(&["-f", &bff_values, "-f", &edge_values]),
        |out| {
            agent_rule_all(
                out,
                &[
                    r#"kubernetes.io/metadata.name: "platform-agents""#,
                    "app.kubernetes.io/component: agent$",
                    "^          port: 8082$",
                ],
            )
        },
    );
    plan.check(
        "edge policy: the agents' port does not admit the edge",
        spec(&["-f", &bff_values, "-f", &edge_values]),
        |out| agent_rule_lacks(out, "platform-edge"),
    );
    {
        let edge_stamp = file("tests/golden/edge-stamp.yaml");
        plan.check("edge policy: the Service and the policy are the golden's (tests/golden/edge-stamp.yaml)", spec(&["-f", &bff_values, "-f", &edge_values]), move |out| { let edge_stamp = read(&edge_stamp)?; same_objects(out, &edge_stamp) });
    }
    // The check of an agent's signature on the thread tools (`orchestrator.agentListener.verify`, ADR 0126 decision 3): OFF by default, so no
    // render above has a `verify` key or a volume of it. On, the Redis URL is a file from a Secret, never a value.
    plan.require(spec(&[
        "-f",
        &bff_values,
        "-f",
        &edge_values,
        "--set",
        "auth.mode=jwt_or_edge",
        "--set",
        "auth.defaultRole=user",
        "--set",
        "orchestrator.agentListener.enabled=true",
    ]));
    plan.check(
        "agent verify off: no verify key in the configuration, no volume of it",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "auth.defaultRole=user",
            "--set",
            "orchestrator.agentListener.enabled=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(!grep(&["-q"], "verify:", cfg)?.0 && !grep(&["-q"], "agent-verify", out)?.0)
        },
    );
    plan.require(spec(
        &[
            &[
                "-f",
                &bff_values,
                "-f",
                &edge_values,
                "--set",
                "auth.mode=jwt_or_edge",
                "--set",
                "auth.defaultRole=user",
            ][..],
            &verify_on[..],
        ]
        .concat(),
    ));
    plan.check("agent verify: the URL is a file, the keys, the audience and the prefixes are written", spec(&[&["-f", &bff_values, "-f", &edge_values, "--set", "auth.mode=jwt_or_edge", "--set", "auth.defaultRole=user"][..], &verify_on[..]].concat()), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^    verify:$", r#"^        url: \{ file: /run/secrets/agent-verify/url \}$"#, r#"^        - "KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc"$"#, r#"^      audience: "http://another-agentic-orchestrator\.another-agentic-system\.svc:8082"$"#, r#"^      recordsPrefix: "edge:"$"#, r#"^      replayPrefix: "orchestrator:"$"#]) });
    plan.check(
        "agent verify: the Redis URL is mounted from the named Secret, key url",
        spec(
            &[
                &[
                    "-f",
                    &bff_values,
                    "-f",
                    &edge_values,
                    "--set",
                    "auth.mode=jwt_or_edge",
                    "--set",
                    "auth.defaultRole=user",
                ][..],
                &verify_on[..],
            ]
            .concat(),
        ),
        |out| {
            Ok(grep(&["-Fq"], r#"secretName: "idp-redis""#, out)?.0
                && grep(&["-q"], "mountPath: /run/secrets/agent-verify$", out)?.0)
        },
    );
    plan.check(
        "agent verify: no CA mounted without a ConfigMap",
        spec(
            &[
                &[
                    "-f",
                    &bff_values,
                    "-f",
                    &edge_values,
                    "--set",
                    "auth.mode=jwt_or_edge",
                    "--set",
                    "auth.defaultRole=user",
                ][..],
                &verify_on[..],
            ]
            .concat(),
        ),
        |out| Ok(!grep(&["-q"], "agent-verify-ca", out)?.0),
    );
    plan.require(spec(
        &[
            &[
                "-f",
                &bff_values,
                "-f",
                &edge_values,
                "--set",
                "auth.mode=jwt_or_edge",
                "--set",
                "auth.defaultRole=user",
            ][..],
            &verify_on[..],
            &[
                "--set",
                "orchestrator.agentListener.verify.caConfigMap.name=cluster-ca",
                "--set",
                "orchestrator.agentListener.verify.cluster=true",
                "--set",
                "orchestrator.agentListener.verify.audience=https://agents.example:8082",
            ][..],
        ]
        .concat(),
    ));
    plan.check("agent verify: a CA ConfigMap is mounted and named, the cluster and the audience are the values'", spec(&[&["-f", &bff_values, "-f", &edge_values, "--set", "auth.mode=jwt_or_edge", "--set", "auth.defaultRole=user"][..], &verify_on[..], &["--set", "orchestrator.agentListener.verify.caConfigMap.name=cluster-ca", "--set", "orchestrator.agentListener.verify.cluster=true", "--set", "orchestrator.agentListener.verify.audience=https://agents.example:8082"][..]].concat()), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^        cluster: true$", r#"^        caFile: "/run/secrets/agent-verify-ca/ca\.pem"$"#, r#"^      audience: "https://agents\.example:8082"$"#]) });
    plan.refuses("agent verify: a name is needed", spec(&["-f", &bff_values, "-f", &edge_values, "--set", "auth.mode=jwt_or_edge", "--set", "auth.defaultRole=user", "--set", "orchestrator.agentListener.enabled=true", "--set", "orchestrator.agentListener.verify.enabled=true", "--set", "orchestrator.agentListener.verify.idpKeys[0]=KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc"]));
    plan.refused_says("orchestrator.agentListener.verify.redisUrlSecret.name and .key are required", "agent verify: no Secret named", spec(&["-f", &bff_values, "-f", &edge_values, "--set", "auth.mode=jwt_or_edge", "--set", "auth.defaultRole=user", "--set", "orchestrator.agentListener.enabled=true", "--set", "orchestrator.agentListener.verify.enabled=true", "--set", "orchestrator.agentListener.verify.idpKeys[0]=KGqrXh_xrtPcJ_3nBd_TIJ9WeHGZ_E2yK9yi6A5SKLc"]));
    plan.refused_says(
        "orchestrator.agentListener.verify.idpKeys must be 1 to 4",
        "agent verify: no key",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "auth.defaultRole=user",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.verify.enabled=true",
            "--set",
            "orchestrator.agentListener.verify.redisUrlSecret.name=idp-redis",
        ]),
    );
    plan.refused_says(
        "each key is 32 bytes in base64url",
        "agent verify: a key of the wrong length",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "auth.defaultRole=user",
            "--set",
            "orchestrator.agentListener.enabled=true",
            "--set",
            "orchestrator.agentListener.verify.enabled=true",
            "--set",
            "orchestrator.agentListener.verify.redisUrlSecret.name=idp-redis",
            "--set",
            "orchestrator.agentListener.verify.idpKeys[0]=short",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.verify.enabled needs orchestrator.agentListener.enabled: true",
        "agent verify: without the agents' listener",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=jwt_or_edge",
            "--set",
            "auth.defaultRole=user",
            "--set",
            "orchestrator.agentListener.enabled=false",
            "--set",
            "orchestrator.surfaces={agui}",
            "--set",
            "orchestrator.agentListener.verify.enabled=true",
        ]),
    );
    plan.refused_says(
        "orchestrator.agentListener.verify.caConfigMap.key must be a ConfigMap key",
        "agent verify: a CA key that is a path",
        spec(
            &[
                &[
                    "-f",
                    &bff_values,
                    "-f",
                    &edge_values,
                    "--set",
                    "auth.mode=jwt_or_edge",
                    "--set",
                    "auth.defaultRole=user",
                ][..],
                &verify_on[..],
                &[
                    "--set",
                    "orchestrator.agentListener.verify.caConfigMap.name=cluster-ca",
                    "--set",
                    "orchestrator.agentListener.verify.caConfigMap.key=../ca.pem",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.require(spec(&[
        "-f",
        &bff_values,
        "-f",
        &edge_values,
        "--set",
        "chat.enabled=true",
        "--set",
        "orchestrator.surfaces={agui}",
        "--set",
        "orchestrator.agentListener.enabled=false",
    ]));
    plan.check(
        "edge policy without the thread tools: no agent on the API port, and no agents' port",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "chat.enabled=true",
            "--set",
            "orchestrator.surfaces={agui}",
            "--set",
            "orchestrator.agentListener.enabled=false",
        ]),
        |out| api_rule_lacks(out, "component: chat$|platform-agents"),
    );
    plan.check(
        "edge policy without the thread tools: no rule for 8082",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "chat.enabled=true",
            "--set",
            "orchestrator.surfaces={agui}",
            "--set",
            "orchestrator.agentListener.enabled=false",
        ]),
        |out| lacks(out, "port: 8082$"),
    );
    plan.refused_says(
        "auth.mode jwt_or_edge needs networkPolicy.enabled: true",
        "edge policy: the NetworkPolicy off",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "networkPolicy.enabled=false",
        ]),
    );
    plan.refused_says(
        "auth.mode jwt_or_edge refuses networkPolicy.bff",
        "edge policy: a BFF on the stamp's port",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set-json",
            r#"networkPolicy.bff={"namespace":"bff","matchLabels":{"app":"bff"}}"#,
        ]),
    );
    plan.refused_says(
        "needs networkPolicy.bff or networkPolicy.callers",
        "edge policy: no caller named",
        spec(&[
            "-f",
            &bff_values,
            "-f",
            &edge_values,
            "--set",
            "auth.mode=edge",
            "--set",
            "networkPolicy.callers=null",
        ]),
    );
    plan.refused_says("networkPolicy.callers[0] is also networkPolicy.agentCallers[0]", "edge policy: one pod both the edge and an agent", spec(&["-f", &bff_values, "-f", &edge_values, "--set-json", r#"networkPolicy.agentCallers=[{"namespace":"platform-edge","matchLabels":{"app.kubernetes.io/controller":"main"}}]"#]));
}

/// The shell's `UPDATE_GOLDEN`: any value but the empty one asks for the golden to be rewritten.
fn update_golden(asked: Option<std::ffi::OsString>) -> bool {
    asked.is_some_and(|v| !v.is_empty())
}

/// The `ConfigMap`'s emitted comments, then the configuration's `auth:` up to the next top-level key.
fn auth_section(render: &str) -> Result<String> {
    let map = doc(render, "ConfigMap", "another-agentic-orchestrator");
    let comments = grep(&["-E"], "^# ", &map)?.1;
    let program = "/^auth:$/ { on = 1; print; next } on && /^[^ ]/ { on = 0 } on";
    Ok(comments + &awk_out(program, &config_of(render, "config.yaml"))?)
}

/// The auth section is the golden's, byte for byte; with `update` it becomes the golden instead.
fn golden_auth(render: &str, golden: &str, update: bool) -> Result<bool> {
    let section = auth_section(render)?;
    if update {
        return Ok(std::fs::write(golden, section).is_ok());
    }
    Ok(std::fs::read(golden).is_ok_and(|g| g == section.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RENDER: &str = "---\nkind: ConfigMap\nmetadata:\n  name: another-agentic-orchestrator\n# said\ndata:\n  config.yaml: |\n    auth:\n      mode: jwt\n    x: 1\n";

    #[test]
    fn the_auth_golden_is_written_only_when_asked_for() {
        let tmp = crate::util::TempDir::new("auth-golden").unwrap();
        let path = tmp.path().join("auth.yaml").display().to_string();
        assert!(!golden_auth(RENDER, &path, false).unwrap());
        assert!(!std::path::Path::new(&path).exists());
        assert!(golden_auth(RENDER, &path, true).unwrap());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# said\nauth:\n  mode: jwt\n"
        );
        assert!(golden_auth(RENDER, &path, false).unwrap());
        std::fs::write(&path, "other\n").unwrap();
        assert!(!golden_auth(RENDER, &path, false).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "other\n");
    }

    #[test]
    fn update_golden_needs_a_value() {
        assert!(!update_golden(None));
        assert!(!update_golden(Some("".into())));
        assert!(update_golden(Some("1".into())));
    }
}
