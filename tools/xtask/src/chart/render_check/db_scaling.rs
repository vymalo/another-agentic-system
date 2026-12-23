//! Scaling the database: `database.instances`, `database.resources` and the connection pooler
//! (issue #290; README.md, "Scaling the database").
//!
//! Off by default, and then the render is the one of a chart that has never heard of it: the Cluster
//! has `instances: 1` and no `resources`, there is no Pooler, and the orchestrator reads the app
//! Secret's `uri` as a file. Scaled out: three instances with resources. With the pooler: a Pooler
//! (transaction mode, with `max_prepared_statements`), the orchestrator's `database.url` the pooler's
//! Service and its `database.directUrl` the cluster's own `-rw` Service, both composed by the
//! Deployment from the app Secret's keys, so that no `ConfigMap` holds a URL or a password. The agents'
//! databases are never pooled.

use anyhow::{Context, Result};

use super::text::{
    all_in, awk_out, config_of, count, doc, has, images_ok, lacks, line_after, literal_secret_env,
    top_level_block,
};
use super::{Chart, Plan, Spec};
use super::{awk, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let pool_values = file("tests/pooler.values.yaml");
    {
        let values = file("values.yaml");
        plan.plain("scale: values.yaml defaults: database.instances 1, database.resources empty, the pooler off with no resources", move || vals_default_off(&values));
    }
    {
        let values = file("values.yaml");
        plan.plain("scale: values.yaml's pooler parameters are strings, max_prepared_statements among them, and the pool mode is not a value", move || vals_pooler_parameters(&values));
    }
    plan.require(spec(&[]));
    plan.check(
        "scale: the default render has no Pooler, no ORCH_DB_ variable and nothing of the pooler",
        spec(&[]),
        |out| lacks(out, "^kind: Pooler$|ORCH_DB_|db-pooler|poolMode"),
    );
    plan.check(
        "scale: the default Cluster has instances: 1 ...",
        spec(&[]),
        |out| {
            has(
                &doc(out, "Cluster", "another-agentic-db"),
                "^  instances: 1$",
            )
        },
    );
    plan.check(
        "scale: ... and no resources key",
        spec(&[]),
        cluster_lacks_resources,
    );
    plan.check(
        "scale: the default configuration reads the app Secret's uri file ...",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            has(cfg, r#"^  url: \{ file: /run/secrets/db/uri \}$"#)
        },
    );
    plan.check("scale: ... and has no directUrl", spec(&[]), |out| {
        let cfg = &config_of(out, "config.yaml");
        lacks(cfg, "directUrl")
    });
    plan.check(
        "scale: the default Deployment mounts the app Secret's uri file",
        spec(&[]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "^              mountPath: /run/secrets/db$",
            )
        },
    );
    // Three instances with resources, no pooler: only the Cluster changes.
    plan.require(spec(&[
        "--set",
        "database.instances=3",
        "--set",
        "database.resources.requests.cpu=500m",
        "--set",
        "database.resources.requests.memory=1Gi",
        "--set",
        "database.resources.limits.memory=2Gi",
    ]));
    plan.check("scale: database.instances and database.resources are the Cluster's spec.instances and spec.resources", spec(&["--set", "database.instances=3", "--set", "database.resources.requests.cpu=500m", "--set", "database.resources.requests.memory=1Gi", "--set", "database.resources.limits.memory=2Gi"]), |out| { let sec = &doc(out, "Cluster", "another-agentic-db"); all_in(sec, &["^  instances: 3$", "^  resources:$", "^    limits:$", "^      memory: 2Gi$", "^    requests:$", "^      cpu: 500m$", "^      memory: 1Gi$"]) });
    plan.check(
        "scale: ... spec.resources comes right before spec.storage",
        spec(&[
            "--set",
            "database.instances=3",
            "--set",
            "database.resources.requests.cpu=500m",
            "--set",
            "database.resources.requests.memory=1Gi",
            "--set",
            "database.resources.limits.memory=2Gi",
        ]),
        |out| {
            let sec = &doc(out, "Cluster", "another-agentic-db");
            line_after(sec, "^  storage:$", -1, "^      memory: 1Gi$")
        },
    );
    plan.check(
        "scale: three instances alone render no Pooler and leave the orchestrator on the uri file",
        spec(&[
            "--set",
            "database.instances=3",
            "--set",
            "database.resources.requests.cpu=500m",
            "--set",
            "database.resources.requests.memory=1Gi",
            "--set",
            "database.resources.limits.memory=2Gi",
        ]),
        |out| Ok(lacks(out, "^kind: Pooler$|ORCH_DB_")? && has(out, "/run/secrets/db/uri")?),
    );
    plan.runs("scale: three instances and resources change the Cluster and nothing else (no other pod restarts)", vec![spec(&[]), spec(&["--set", "database.instances=3", "--set", "database.resources.requests.cpu=500m", "--set", "database.resources.requests.memory=1Gi", "--set", "database.resources.limits.memory=2Gi"])], |r| same_elsewhere(&r[0].out, &r[1].out));
    plan.runs(
        "scale: ... and the orchestrator's ConfigMap and Deployment are the default's",
        vec![
            spec(&[]),
            spec(&[
                "--set",
                "database.instances=3",
                "--set",
                "database.resources.requests.cpu=500m",
                "--set",
                "database.resources.requests.memory=1Gi",
                "--set",
                "database.resources.limits.memory=2Gi",
            ]),
        ],
        |r| orchestrator_docs_same(&r[0].out, &r[1].out),
    );
    // The pooler on, with a fixture away from the defaults (three instances, resources everywhere, default_pool_size 30).
    plan.require(spec(&["-f", &pool_values]));
    plan.check("pooler: one Pooler, the CloudNativePG kind, named for the release and not like the cluster (CloudNativePG refuses that)", spec(&["-f", &pool_values]), |out| { let sec = &doc(out, "Pooler", "another-agentic-db-pooler"); Ok(count(out, "^kind: Pooler$", 1)? && has(sec, r#"^apiVersion: postgresql\.cnpg\.io/v1$"#)? && has(sec, "^  name: another-agentic-db-pooler$")? && lacks(sec, "^  name: another-agentic-db$")?) });
    plan.check(
        "pooler: it is read/write and two pods",
        spec(&["-f", &pool_values]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            all_in(sec, &["^  type: rw$", "^  instances: 2$"])
        },
    );
    plan.check(
        "pooler: it is of the orchestrator's Cluster (the name is under spec.cluster)",
        spec(&["-f", &pool_values]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            line_after(sec, "^  cluster:$", 1, "^    name: another-agentic-db$")
        },
    );
    plan.check(
        "pooler: the pool mode is transaction, under spec.pgbouncer",
        spec(&["-f", &pool_values]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            line_after(sec, "^  pgbouncer:$", 1, "^    poolMode: transaction$")
        },
    );
    plan.check(
        "pooler: no other pool mode anywhere (session and statement mode break the orchestrator)",
        spec(&["-f", &pool_values]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            Ok(!grep(&["-Eqi"], "poolMode: (session|statement)|pool_mode", sec)?.0)
        },
    );
    plan.check("pooler: the parameters are strings in key order, max_prepared_statements among them, default_pool_size from the fixture", spec(&["-f", &pool_values]), |out| { let sec = &doc(out, "Pooler", "another-agentic-db-pooler"); all_in(sec, &[r#"^      default_pool_size: "30"$"#, r#"^      max_client_conn: "1000"$"#, r#"^      max_prepared_statements: "200"$"#]) });
    plan.check("pooler: PgBouncer's resources are on a container named pgbouncer (the operator merges by that name)", spec(&["-f", &pool_values]), |out| { let sec = &doc(out, "Pooler", "another-agentic-db-pooler"); line_after(sec, "^        - name: pgbouncer$", 1, "^          resources:$") });
    plan.check(
        "pooler: ... with the fixture's requests and limit",
        spec(&["-f", &pool_values]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            all_in(
                sec,
                &[
                    "^              cpu: 100m$",
                    "^              memory: 128Mi$",
                    "^              memory: 256Mi$",
                ],
            )
        },
    );
    plan.check(
        "pooler: the Cluster is three instances, as the fixture says",
        spec(&["-f", &pool_values]),
        |out| {
            has(
                &doc(out, "Cluster", "another-agentic-db"),
                "^  instances: 3$",
            )
        },
    );
    plan.check(
        "pooler: database.url and database.directUrl are { env } references",
        spec(&["-f", &pool_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    r#"^  url: \{ env: ORCH_DB_POOLED_URL \}$"#,
                    r#"^  directUrl: \{ env: ORCH_DB_DIRECT_URL \}$"#,
                ],
            )
        },
    );
    plan.check(
        "pooler: the configuration names no file of the app Secret and holds no URL",
        spec(&["-f", &pool_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "/run/secrets/db|postgres(ql)?://")
        },
    );
    plan.check(
        "pooler: no ConfigMap holds a URL, a password or a host of the database",
        spec(&["-f", &pool_values]),
        |out| {
            lacks(
                &doc(out, "ConfigMap", ""),
                "postgres(ql)?://|password|db-rw|db-pooler",
            )
        },
    );
    plan.check(
        "pooler: ORCH_DB_POOLED_URL is the app Secret's role on the pooler's Service, port 5432",
        spec(&["-f", &pool_values]),
        |out| pooled_url_ok(&doc(out, "Deployment", "another-agentic-orchestrator")),
    );
    plan.check(
        "pooler: ORCH_DB_DIRECT_URL is the same role on the cluster's -rw Service, port 5432",
        spec(&["-f", &pool_values]),
        |out| direct_url_ok(&doc(out, "Deployment", "another-agentic-orchestrator")),
    );
    plan.check(
        "pooler: the three Secret keys are declared above the two URLs that name them",
        spec(&["-f", &pool_values]),
        |out| env_before_urls(&doc(out, "Deployment", "another-agentic-orchestrator")),
    );
    plan.check("pooler: username, password and dbname come from the app Secret's keys (secretKeyRef, never a value)", spec(&["-f", &pool_values]), |out| secret_keys_ok(&doc(out, "Deployment", "another-agentic-orchestrator")));
    plan.check(
        "pooler: the Deployment mounts no uri file and no db volume any more",
        spec(&["-f", &pool_values]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            lacks(
                sec,
                "mountPath: /run/secrets/db|path: uri|^        - name: db$",
            )
        },
    );
    plan.check(
        "pooler: no secret-named environment variable has a literal value",
        spec(&["-f", &pool_values]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "pooler: every image is still pinned",
        spec(&["-f", &pool_values]),
        images_ok,
    );
    plan.runs("pooler: the orchestrator restarts when the pooler comes (the checksum of its configuration moves)", vec![spec(&[]), spec(&["-f", &pool_values])], |r| checksum_moved(&r[0].out, &r[1].out));
    plan.check("pooler: the agents' databases stay direct: no ExternalSecret names the pooler, the chat agent's URI is on the -rw Service", spec(&["-f", &pool_values]), externalsecrets_direct);
    plan.runs("pooler: turning it on changes the Cluster, the orchestrator's ConfigMap and Deployment and adds the Pooler, and no other document", vec![spec(&[]), spec(&["-f", &pool_values])], |r| same_elsewhere(&r[0].out, &r[1].out));
    // The pooler with the coders: their URIs are the direct ones.
    plan.require(spec(&[
        "-f",
        &pool_values,
        "-f",
        &file("tests/coders.values.yaml"),
    ]));
    plan.check("pooler, two coders: each coder's database URI is on the -rw Service, and no ExternalSecret names the pooler", spec(&["-f", &pool_values, "-f", &file("tests/coders.values.yaml")]), coders_direct);
    // Defaults of the pooler when only `enabled` is set: two pods, transaction, the three parameters, no template (no resources).
    plan.require(spec(&["--set", "database.pooler.enabled=true"]));
    plan.check("pooler, enabled alone: two pods, transaction, 200 prepared statements, 1000 clients and a pool of 20", spec(&["--set", "database.pooler.enabled=true"]), |out| { let sec = &doc(out, "Pooler", "another-agentic-db-pooler"); all_in(sec, &["^  instances: 2$", "^    poolMode: transaction$", r#"^      max_prepared_statements: "200"$"#, r#"^      max_client_conn: "1000"$"#, r#"^      default_pool_size: "20"$"#]) });
    plan.check(
        "pooler, enabled alone: no template key (no resources, nothing to merge)",
        spec(&["--set", "database.pooler.enabled=true"]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            lacks(sec, "^  template:")
        },
    );
    plan.require(spec(&[
        "--set",
        "database.pooler.enabled=true",
        "--set-json",
        "database.pooler.parameters.max_client_conn=1000000",
        "--set-string",
        "database.pooler.parameters.max_prepared_statements=500",
    ]));
    plan.check("pooler: a number from a values file or JSON (a float64) is written whole (1000000, never 1e+06), a string as it is", spec(&["--set", "database.pooler.enabled=true", "--set-json", "database.pooler.parameters.max_client_conn=1000000", "--set-string", "database.pooler.parameters.max_prepared_statements=500"]), |out| { all_in(out, &[r#"^      max_client_conn: "1000000"$"#, r#"^      max_prepared_statements: "500"$"#]) });
    plan.require(spec(&[
        "--set",
        "database.pooler.enabled=true",
        "--set",
        "database.pooler.parameters.max_client_conn=null",
    ]));
    plan.check(
        "pooler: a parameter set to null is dropped (Helm deletes the key) and the others stay",
        spec(&[
            "--set",
            "database.pooler.enabled=true",
            "--set",
            "database.pooler.parameters.max_client_conn=null",
        ]),
        |out| {
            let sec = &doc(out, "Pooler", "another-agentic-db-pooler");
            Ok(!grep(&["-q"], "max_client_conn", sec)?.0
                && has(sec, r#"^      max_prepared_statements: "200"$"#)?)
        },
    );
    // Refusals, and what is accepted.
    // The floor (ADR 0107 decision 4): an image below PostgreSQL 18, or one whose tag names no major, is refused; 18 and 19 render.
    plan.refused_says(
        "below the floor",
        "database.imageName PostgreSQL 17 (ADR 0107's floor)",
        spec(&[
            "--set",
            "database.imageName=ghcr.io/cloudnative-pg/postgresql:17.6-standard-trixie",
        ]),
    );
    plan.refused_says(
        "below the floor",
        "database.imageName PostgreSQL 9.6 (one digit, below the floor)",
        spec(&["--set", "database.imageName=postgres:9.6"]),
    );
    plan.refused_says(
        "must name the PostgreSQL major",
        "database.imageName with no tag",
        spec(&[
            "--set",
            "database.imageName=ghcr.io/cloudnative-pg/postgresql",
        ]),
    );
    plan.refused_says("must name the PostgreSQL major", "database.imageName pinned by digest only", spec(&["--set", "database.imageName=ghcr.io/cloudnative-pg/postgresql@sha256:1abcfd1cac6d53cda5185706819aab36d66a4ed88e99fc2ae44ab0826aa99f00"]));
    plan.refused_says(
        "must name the PostgreSQL major",
        "database.imageName whose tag names no major",
        spec(&[
            "--set",
            "database.imageName=registry.example.org:5000/pg:latest",
        ]),
    );
    plan.accepts(
        "database.imageName PostgreSQL 18.0 renders (the floor itself)",
        spec(&[
            "--set",
            "database.imageName=ghcr.io/cloudnative-pg/postgresql:18.0-standard-trixie",
        ]),
    );
    plan.accepts("database.imageName PostgreSQL 19 renders, a registry port and a digest included", spec(&["--set", "database.imageName=registry.example.org:5000/postgresql:19.0-standard-trixie@sha256:1abcfd1cac6d53cda5185706819aab36d66a4ed88e99fc2ae44ab0826aa99f00"]));
    plan.accepts(
        "database.imageName empty renders (CloudNativePG's own default image)",
        spec(&["--set", "database.imageName="]),
    );
    plan.refuses(
        "refused: database.instances 0",
        spec(&["--set", "database.instances=0"]),
    );
    plan.refuses(
        "refused: database.instances negative",
        spec(&["--set", "database.instances=-1"]),
    );
    plan.refuses(
        "refused: database.instances not whole",
        spec(&["--set-json", "database.instances=1.5"]),
    );
    plan.refuses(
        "refused: database.instances a string",
        spec(&["--set-string", "database.instances=3"]),
    );
    plan.refuses(
        "refused: database.instances null",
        spec(&["--set-json", "database.instances=null"]),
    );
    plan.refuses(
        "refused: database.instances above the typo guard (20)",
        spec(&["--set", "database.instances=21"]),
    );
    plan.refuses(
        "refused: database.pooler.instances 0, with the pooler on",
        spec(&["-f", &pool_values, "--set", "database.pooler.instances=0"]),
    );
    plan.refuses(
        "refused: database.pooler.instances not whole, with the pooler on",
        spec(&[
            "-f",
            &pool_values,
            "--set-json",
            "database.pooler.instances=2.5",
        ]),
    );
    plan.refuses(
        "refused: database.pooler.instances 0, with the pooler off (found when written)",
        spec(&["--set", "database.pooler.instances=0"]),
    );
    plan.refuses(
        "refused: database.pooler.enabled as the string true (the string false would be on)",
        spec(&["--set-string", "database.pooler.enabled=true"]),
    );
    plan.refuses(
        "refused: the pooler with max_prepared_statements 0",
        spec(&[
            "-f",
            &pool_values,
            "--set",
            "database.pooler.parameters.max_prepared_statements=0",
        ]),
    );
    plan.refuses(
        "refused: the pooler with max_prepared_statements the string 0",
        spec(&[
            "-f",
            &pool_values,
            "--set-string",
            "database.pooler.parameters.max_prepared_statements=0",
        ]),
    );
    plan.refuses(
        "refused: the pooler with max_prepared_statements negative",
        spec(&[
            "-f",
            &pool_values,
            "--set",
            "database.pooler.parameters.max_prepared_statements=-1",
        ]),
    );
    plan.refuses(
        "refused: the pooler with max_prepared_statements not whole",
        spec(&[
            "-f",
            &pool_values,
            "--set-json",
            "database.pooler.parameters.max_prepared_statements=1.5",
        ]),
    );
    plan.refuses(
        "refused: the pooler with max_prepared_statements not a number",
        spec(&[
            "-f",
            &pool_values,
            "--set-string",
            "database.pooler.parameters.max_prepared_statements=lots",
        ]),
    );
    plan.refuses(
        "refused: the pooler with max_prepared_statements removed (null)",
        spec(&[
            "-f",
            &pool_values,
            "--set",
            "database.pooler.parameters.max_prepared_statements=null",
        ]),
    );
    plan.refuses(
        "refused: the pooler with all its parameters removed",
        spec(&[
            "-f",
            &pool_values,
            "--set-json",
            "database.pooler.parameters=null",
        ]),
    );
    plan.refuses(
        "refused: the pooler with the parameters a list",
        spec(&[
            "-f",
            &pool_values,
            "--set-json",
            r#"database.pooler.parameters=["max_prepared_statements"]"#,
        ]),
    );
    plan.refused_saying(
        "max_prepared_statements",
        "the pooler with max_prepared_statements 0 says which setting",
        spec(&[
            "-f",
            &pool_values,
            "--set",
            "database.pooler.parameters.max_prepared_statements=0",
        ]),
    );
    plan.refuses(
        "refused: pool_mode among the parameters (the mode is not a value)",
        spec(&[
            "-f",
            &pool_values,
            "--set-string",
            "database.pooler.parameters.pool_mode=session",
        ]),
    );
    plan.refuses(
        "refused: poolMode among the parameters",
        spec(&[
            "-f",
            &pool_values,
            "--set-string",
            "database.pooler.parameters.poolMode=statement",
        ]),
    );
    plan.refuses(
        "refused: a parameter that is a boolean",
        spec(&[
            "-f",
            &pool_values,
            "--set-json",
            "database.pooler.parameters.server_round_robin=true",
        ]),
    );
    plan.refuses(
        "refused: a parameter that is a map",
        spec(&[
            "-f",
            &pool_values,
            "--set-json",
            r#"database.pooler.parameters.x_y={"a":1}"#,
        ]),
    );
    plan.refuses(
        "refused: a parameter named in capitals",
        spec(&[
            "-f",
            &pool_values,
            "--set-string",
            "database.pooler.parameters.MAX_CLIENT_CONN=10",
        ]),
    );
    plan.refuses(
        "refused: database.resources with a misspelt key (limit)",
        spec(&[
            "--set-json",
            r#"database.resources={"limit":{"memory":"2Gi"}}"#,
        ]),
    );
    plan.refuses(
        "refused: database.resources a list",
        spec(&["--set-json", "database.resources=[]"]),
    );
    plan.refuses(
        "refused: database.pooler.resources with a misspelt key (request)",
        spec(&[
            "--set-json",
            r#"database.pooler.resources={"request":{"cpu":"100m"}}"#,
        ]),
    );
    plan.refuses(
        "refused: database.pooler.resources a string",
        spec(&["--set-string", "database.pooler.resources=big"]),
    );
    instances_accepted(
        plan,
        "scale: database.instances of 1, 3 and 20 are accepted",
    );
    pooler_instances_accepted(
        plan,
        "scale: ... and the pooler's of 1, 2 and 20",
        &pool_values,
    );
    plan.accepts("scale: max_prepared_statements 0 is not looked at while the pooler is off (nothing of it is written)", spec(&["--set", "database.pooler.parameters.max_prepared_statements=0"]));
    mps_accepted(
        plan,
        "scale: max_prepared_statements of 1, 200 and 5000 (numbers and strings) are accepted with the pooler on",
        &pool_values,
    );
    plan.require(spec(&[]));
}

fn database_values(values: &str) -> Result<String> {
    let values = std::fs::read_to_string(values).context("read values.yaml")?;
    top_level_block(&values, "database")
}

fn vals_default_off(values: &str) -> Result<bool> {
    all_in(
        &database_values(values)?,
        &[
            "^  instances: 1$",
            r"^  resources: \{\}$",
            "^    enabled: false$",
            r"^    resources: \{\}$",
        ],
    )
}

fn vals_pooler_parameters(values: &str) -> Result<bool> {
    let block = database_values(values)?;
    Ok(all_in(
        &block,
        &[
            r#"^      max_prepared_statements: "200"$"#,
            r#"^      max_client_conn: "1000"$"#,
            r#"^      default_pool_size: "20"$"#,
        ],
    )? && lacks(&block, "^ +pool_?[mM]ode:")?)
}

/// The render without the documents the pooler changes (the Pooler, the Cluster, the orchestrator's
/// `ConfigMap` and Deployment).
fn pool_strip(render: &str) -> Result<String> {
    let program = r#"
    function flush() {
      if (buf != "" && buf !~ /(^|\n)kind: (Pooler|Cluster)\n/ && !(buf ~ /(^|\n)kind: (ConfigMap|Deployment)\n/ && buf ~ /\n  name: another-agentic-orchestrator\n/)) printf "---\n%s", buf
      buf = ""
    }
    /^---$/ { flush(); next }
    { buf = buf $0 "\n" }
    END { flush() }"#;
    awk_out(program, render)
}

fn same_elsewhere(default: &str, render: &str) -> Result<bool> {
    let shown = |out: &str| -> Result<String> { Ok(grep(&["-v"], "^$", &pool_strip(out)?)?.1) };
    Ok(shown(default)? == shown(render)?)
}

fn orchestrator_doc(render: &str, kind: &str) -> String {
    doc(render, kind, "another-agentic-orchestrator")
}

fn orchestrator_docs_same(default: &str, render: &str) -> Result<bool> {
    Ok(["ConfigMap", "Deployment"]
        .iter()
        .all(|kind| orchestrator_doc(default, kind) == orchestrator_doc(render, kind)))
}

/// The orchestrator's pod restarts when its configuration does.
fn checksum_moved(default: &str, render: &str) -> Result<bool> {
    let sum = |out: &str| -> Result<String> {
        Ok(grep(
            &["-E"],
            "checksum/config:",
            &orchestrator_doc(out, "Deployment"),
        )?
        .1)
    };
    Ok(sum(default)? != sum(render)?)
}

fn cluster_lacks_resources(render: &str) -> Result<bool> {
    Ok(!has(
        &doc(render, "Cluster", "another-agentic-db"),
        "^  resources:",
    )?)
}

/// The URL is the app Secret's role on `service`, port 5432.
fn url_on(deployment: &str, service: &str) -> Result<bool> {
    let line = format!(
        r#"value: "postgresql://$(ORCH_DB_USER):$(ORCH_DB_PASSWORD)@{service}.another-agentic-system.svc:5432/$(ORCH_DB_NAME)""#
    );
    Ok(grep(&["-Fq"], &line, deployment)?.0)
}

fn pooled_url_ok(deployment: &str) -> Result<bool> {
    url_on(deployment, "another-agentic-db-pooler")
}

fn direct_url_ok(deployment: &str) -> Result<bool> {
    url_on(deployment, "another-agentic-db-rw")
}

/// The kubelet expands `$(NAME)` from the variables declared above it: the three Secret keys come
/// first.
fn env_before_urls(deployment: &str) -> Result<bool> {
    let program = r#"/- name: ORCH_DB_USER$/ { u = NR } /- name: ORCH_DB_PASSWORD$/ { p = NR } /- name: ORCH_DB_NAME$/ { n = NR } /- name: ORCH_DB_POOLED_URL$/ { a = NR } /- name: ORCH_DB_DIRECT_URL$/ { d = NR }
       END { exit !(u && p && n && a && d && u < a && p < a && n < a && u < d && p < d && n < d) }"#;
    Ok(awk(program, deployment)?.0)
}

fn secret_keys_ok(deployment: &str) -> Result<bool> {
    let program = r#"/- name: ORCH_DB_USER$/ { f = 1 } f == 1 && /key: username$/ { a = 1 } /- name: ORCH_DB_PASSWORD$/ { f = 2 } f == 2 && /key: password$/ { b = 1 } /- name: ORCH_DB_NAME$/ { f = 3 } f == 3 && /key: dbname$/ { c = 1 }
       END { exit !(a && b && c) }"#;
    Ok(awk(program, deployment)?.0
        && count(
            deployment,
            "^                  name: another-agentic-db-app$",
            3,
        )?)
}

fn externalsecrets_direct(render: &str) -> Result<bool> {
    let secrets = doc(render, "ExternalSecret", "");
    Ok(!grep(&["-q"], "db-pooler", &secrets)?.0
        && has(
            &secrets,
            r#"uri: "postgresql://agent:.*@another-agentic-db-rw\.another-agentic-system\.svc:5432/agent""#,
        )?)
}

fn coders_direct(render: &str) -> Result<bool> {
    let secrets = doc(render, "ExternalSecret", "");
    Ok(count(
        &secrets,
        r#"uri: "postgresql://coder(vymalo|stephane):.*@another-agentic-db-rw\.another-agentic-system\.svc:5432/coder(vymalo|stephane)""#,
        2,
    )? && !grep(&["-q"], "db-pooler", &secrets)?.0)
}

/// Every one of `specs` renders.
fn all_render(plan: &mut Plan, name: &'static str, specs: Vec<Spec>) {
    plan.runs(name, specs, |r| Ok(r.iter().all(|r| r.ok)));
}

fn instances_accepted(plan: &mut Plan, name: &'static str) {
    let specs = [1, 3, 20]
        .iter()
        .map(|n| spec(&["--set", &format!("database.instances={n}")]))
        .collect();
    all_render(plan, name, specs);
}

fn pooler_instances_accepted(plan: &mut Plan, name: &'static str, pool_values: &str) {
    let specs = [1, 2, 20]
        .iter()
        .map(|n| {
            let set = format!("database.pooler.instances={n}");
            spec(&["-f", pool_values, "--set", &set])
        })
        .collect();
    all_render(plan, name, specs);
}

fn mps_accepted(plan: &mut Plan, name: &'static str, pool_values: &str) {
    let key = "database.pooler.parameters.max_prepared_statements";
    let one = |flag: &str, value: u32| spec(&["-f", pool_values, flag, &format!("{key}={value}")]);
    let mut specs: Vec<Spec> = [1, 200, 5000].iter().map(|v| one("--set", *v)).collect();
    specs.push(one("--set-string", 200));
    all_render(plan, name, specs);
}
