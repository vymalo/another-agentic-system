//! Several orchestrator replicas, and its pool and statement bound.

use super::text::{all_in, config_of, count, doc, has, lacks, read};
use super::{Chart, Plan};
use super::{awk, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let s3args: [&str; 6] = [
        "--set",
        "orchestrator.artifacts.store=s3",
        "--set",
        "orchestrator.artifacts.s3.bucket=agentic-files",
        "--set",
        "orchestrator.artifacts.s3.endpoint=https://s3.example.org",
    ];
    plan.require(spec(&[]));
    plan.check(
        "replicas default: one replica and Recreate",
        spec(&[]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^  replicas: 1$",
            )
        },
    );
    plan.check("replicas default: Recreate", spec(&[]), |out| {
        has(
            &doc(out, "Deployment", "another-agentic-orchestrator"),
            "^    type: Recreate$",
        )
    });
    plan.check(
        "replicas default: no PodDisruptionBudget and no HorizontalPodAutoscaler",
        spec(&[]),
        |out| lacks(out, "^kind: (PodDisruptionBudget|HorizontalPodAutoscaler)$"),
    );
    plan.require(spec(
        &[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat(),
    ));
    plan.check(
        "replicas 2 with s3: two replicas",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^  replicas: 2$",
            )
        },
    );
    plan.check(
        "replicas 2: RollingUpdate and no Recreate",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^    type: RollingUpdate$",
            )
        },
    );
    plan.check(
        "replicas 2: maxUnavailable 0",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^      maxUnavailable: 0$",
            )
        },
    );
    plan.check(
        "replicas 2: maxSurge 1",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^      maxSurge: 1$",
            )
        },
    );
    plan.check(
        "replicas 2: not Recreate",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            lacks(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "type: Recreate",
            )
        },
    );
    plan.check(
        "replicas 2: one PodDisruptionBudget",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| count(out, "^kind: PodDisruptionBudget$", 1),
    );
    plan.check(
        "replicas 2: the budget allows one pod down",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            has(
                &doc(out, "PodDisruptionBudget", "another-agentic-orchestrator"),
                "^  maxUnavailable: 1$",
            )
        },
    );
    plan.check(
        "replicas 2: the budget selects the orchestrator's pods",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| {
            has(
                &doc(out, "PodDisruptionBudget", "another-agentic-orchestrator"),
                "app.kubernetes.io/component: orchestrator",
            )
        },
    );
    plan.check(
        "replicas 2: no HorizontalPodAutoscaler",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| lacks(out, "^kind: HorizontalPodAutoscaler$"),
    );
    plan.check(
        "replicas 2 with s3: no artifacts volume claim",
        spec(&[&s3args[..], &["--set", "orchestrator.replicas=2"][..]].concat()),
        |out| lacks(out, "^  name: another-agentic-artifacts$"),
    );
    plan.refused_says(
        "needs orchestrator.artifacts.store: s3",
        "2 replicas with the directory store (a ReadWriteOnce volume)",
        spec(&["--set", "orchestrator.replicas=2"]),
    );
    plan.refused_says(
        "needs auth.browser.enabled: false",
        "2 replicas with browser tokens (DPoP replay memory is per process)",
        spec(
            &[
                &s3args[..],
                &[
                    "--set",
                    "orchestrator.replicas=2",
                    "--set",
                    "auth.browser.enabled=true",
                ][..],
            ]
            .concat(),
        ),
    );
    plan.refused_says(
        "must be a whole number from 1 to 10",
        "replicas 0",
        spec(&["--set", "orchestrator.replicas=0"]),
    );
    plan.refused_says(
        "must be a whole number from 1 to 10",
        "replicas 1.5",
        spec(&["--set", "orchestrator.replicas=1.5"]),
    );
    plan.refused_says(
        "must be a whole number from 1 to 10",
        "replicas as a string",
        spec(&["--set-string", "orchestrator.replicas=2"]),
    );
    // An external database behind the deployer's own pooler: `database.external.directUriKey` (docs/api/config.md, "Database behind a pooler").
    {
        let values = file("values.yaml");
        plan.plain(
            "external: values.yaml leaves directUriKey empty",
            move || {
                let values = read(&values)?;
                Ok(awk(
                    r#"/^  external:$/ {f=1} f && /directUriKey: ""/ {c=1} END {exit !c}"#,
                    &values,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&[
        "--set",
        "database.external.enabled=true",
        "--set",
        "database.external.existingSecret=orchestrator-database",
        "--set",
        "chat.enabled=false",
    ]));
    plan.check(
        "external, no directUriKey: no directUrl and one key mounted (as before)",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(cfg, "directUrl")? && lacks(out, "path: direct-uri")?)
        },
    );
    plan.require(spec(&[
        "--set",
        "database.external.enabled=true",
        "--set",
        "database.external.existingSecret=orchestrator-database",
        "--set",
        "chat.enabled=false",
        "--set",
        "database.external.uriKey=pooled",
        "--set",
        "database.external.directUriKey=direct",
    ]));
    plan.check(
        "external pooler: url is the uri file and directUrl the direct-uri file, both references",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.external.uriKey=pooled",
            "--set",
            "database.external.directUriKey=direct",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^  url: \{ file: /run/secrets/db/uri \}$"#,
                    r#"^  directUrl: \{ file: /run/secrets/db/direct-uri \}$"#,
                ],
            )
        },
    );
    plan.check("external pooler: the Secret's two keys are mounted, the pooled one as uri and the direct one as direct-uri", spec(&["--set", "database.external.enabled=true", "--set", "database.external.existingSecret=orchestrator-database", "--set", "chat.enabled=false", "--set", "database.external.uriKey=pooled", "--set", "database.external.directUriKey=direct"]), |out| Ok(has(out, "^              - key: pooled$")? && has(out, "^                path: uri$")? && has(out, "^              - key: direct$")? && has(out, "^                path: direct-uri$")?));
    plan.check(
        "external pooler: no URL in the render, no Cluster, no Pooler",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.external.uriKey=pooled",
            "--set",
            "database.external.directUriKey=direct",
        ]),
        |out| Ok(lacks(out, "postgres(ql)?://")? && lacks(out, "^kind: (Cluster|Pooler)$")?),
    );
    plan.refused_says(
        "directUriKey must not be the key of database.external.uriKey",
        "external, the direct key is the pooled key",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.external.directUriKey=uri",
        ]),
    );
    plan.refused_says(
        "database.external.directUriKey must be a Secret key",
        "external, a direct key with a slash",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.external.directUriKey=a/b",
        ]),
    );
    plan.require(spec(&[]));
    plan.check("pool: the default render writes no pool and no statementTimeoutMs, so the pinned image need not know them", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); lacks(cfg, "pool:|statementTimeoutMs|maxConnections") });
    plan.require(spec(&[
        "--set",
        "orchestrator.database.pool.maxConnections=20",
        "--set",
        "orchestrator.database.pool.minConnections=2",
        "--set",
        "orchestrator.database.pool.acquireTimeoutMs=5000",
        "--set",
        "orchestrator.database.pool.idleTimeoutMs=60000",
        "--set",
        "orchestrator.database.pool.maxLifetimeMs=1800000",
        "--set",
        "orchestrator.database.statementTimeoutMs=15000",
    ]));
    plan.check(
        "pool: every value is written under database.pool, as an integer",
        spec(&[
            "--set",
            "orchestrator.database.pool.maxConnections=20",
            "--set",
            "orchestrator.database.pool.minConnections=2",
            "--set",
            "orchestrator.database.pool.acquireTimeoutMs=5000",
            "--set",
            "orchestrator.database.pool.idleTimeoutMs=60000",
            "--set",
            "orchestrator.database.pool.maxLifetimeMs=1800000",
            "--set",
            "orchestrator.database.statementTimeoutMs=15000",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^  pool:$",
                    "^    maxConnections: 20$",
                    "^    minConnections: 2$",
                    "^    acquireTimeoutMs: 5000$",
                    "^    idleTimeoutMs: 60000$",
                    "^    maxLifetimeMs: 1800000$",
                ],
            )
        },
    );
    plan.check(
        "pool: statementTimeoutMs is written under database",
        spec(&[
            "--set",
            "orchestrator.database.pool.maxConnections=20",
            "--set",
            "orchestrator.database.pool.minConnections=2",
            "--set",
            "orchestrator.database.pool.acquireTimeoutMs=5000",
            "--set",
            "orchestrator.database.pool.idleTimeoutMs=60000",
            "--set",
            "orchestrator.database.pool.maxLifetimeMs=1800000",
            "--set",
            "orchestrator.database.statementTimeoutMs=15000",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^  statementTimeoutMs: 15000$")
        },
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.database.pool.maxLifetimeMs=1800000",
    ]));
    plan.check("pool: only what is set is written", spec(&["--set", "orchestrator.database.pool.maxLifetimeMs=1800000"]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(has(cfg, "^    maxLifetimeMs: 1800000$")? && lacks(cfg, "maxConnections|minConnections|acquireTimeoutMs|idleTimeoutMs|statementTimeoutMs")?) });
    plan.require(spec(&[
        "--set",
        "orchestrator.database.statementTimeoutMs=0",
    ]));
    plan.check(
        "pool: a statement bound of 0 (none) is written, not dropped",
        spec(&["--set", "orchestrator.database.statementTimeoutMs=0"]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, "^  statementTimeoutMs: 0$")
        },
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.database.pool.maxConnections=3",
        "--set",
        "orchestrator.database.pool.minConnections=3",
    ]));
    plan.plain("pool: a minimum equal to the size renders", || Ok(true));
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.maxConnections=1",
        spec(&["--set", "orchestrator.database.pool.maxConnections=1"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.maxConnections=1001",
        spec(&["--set", "orchestrator.database.pool.maxConnections=1001"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.maxConnections=2.5",
        spec(&["--set", "orchestrator.database.pool.maxConnections=2.5"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.minConnections=-1",
        spec(&["--set", "orchestrator.database.pool.minConnections=-1"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.acquireTimeoutMs=0",
        spec(&["--set", "orchestrator.database.pool.acquireTimeoutMs=0"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.idleTimeoutMs=-1",
        spec(&["--set", "orchestrator.database.pool.idleTimeoutMs=-1"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.pool.maxLifetimeMs=604800001",
        spec(&[
            "--set",
            "orchestrator.database.pool.maxLifetimeMs=604800001",
        ]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.statementTimeoutMs=-1",
        spec(&["--set", "orchestrator.database.statementTimeoutMs=-1"]),
    );
    plan.refused_says(
        "orchestrator.database.",
        "pool: orchestrator.database.statementTimeoutMs=3600001",
        spec(&["--set", "orchestrator.database.statementTimeoutMs=3600001"]),
    );
    plan.refused_says(
        "orchestrator.database.pool.maxConnections is a whole number",
        "pool: a size that is text",
        spec(&[
            "--set-string",
            "orchestrator.database.pool.maxConnections=ten",
        ]),
    );
    plan.refused_says(
        "minConnections (11) must be at most the pool size",
        "pool: a minimum above the default size of 10",
        spec(&["--set", "orchestrator.database.pool.minConnections=11"]),
    );
    plan.refused_says(
        "minConnections (5) must be at most the pool size",
        "pool: a minimum above the size set",
        spec(&[
            "--set",
            "orchestrator.database.pool.maxConnections=4",
            "--set",
            "orchestrator.database.pool.minConnections=5",
        ]),
    );
}
