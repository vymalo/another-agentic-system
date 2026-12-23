//! An external database (`database.external`).

use super::text::{count, doc, has, lacks, read};
use super::{Chart, Plan};
use super::{awk, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    // On: no CNPG Cluster, Database, Pooler or role, and the orchestrator mounts the key of the deployer's Secret. Off (the default): nothing of it, and the
    // Cluster and the `<cluster>-app` Secret are what they were (the goldens above hold the rest byte for byte).
    {
        let values = file("values.yaml");
        plan.plain("external: values.yaml leaves it off, with no Secret named and the key uri", move || { let values = read(&values)?; Ok(awk(r#"/^  external:$/ {f=1} f && /enabled: false/ {a=1} f && /existingSecret: ""/ {b=1} f && /uriKey: uri/ {c=1} END {exit !(a && b && c)}"#, &values)?.0) });
    }
    plan.require(spec(&[]));
    plan.check(
        "external: off, the Cluster is rendered and the orchestrator reads its app Secret's uri",
        spec(&[]),
        |out| {
            Ok(count(out, "^kind: Cluster$", 1)?
                && has(out, "secretName: another-agentic-db-app$")?)
        },
    );
    plan.require(spec(&[
        "--set",
        "database.external.enabled=true",
        "--set",
        "database.external.existingSecret=orchestrator-database",
        "--set",
        "chat.enabled=false",
    ]));
    plan.check(
        "external: no Cluster, no Database, no Pooler and no ObjectStore",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
        ]),
        |out| {
            lacks(
                out,
                "^kind: (Cluster|Database|Pooler|ObjectStore|ScheduledBackup)$",
            )
        },
    );
    plan.check("external: the orchestrator mounts the deployer's Secret, key uri, at the file it always read", spec(&["--set", "database.external.enabled=true", "--set", "database.external.existingSecret=orchestrator-database", "--set", "chat.enabled=false"]), |out| Ok(has(out, "^            secretName: orchestrator-database$")? && has(out, "^              - key: uri$")? && lacks(out, "another-agentic-db-app")?));
    plan.check("external: the Secret is the deployer's: no ExternalSecret or Secret of the chart is named orchestrator-database", spec(&["--set", "database.external.enabled=true", "--set", "database.external.existingSecret=orchestrator-database", "--set", "chat.enabled=false"]), |out| Ok(lacks(&doc(out, "ExternalSecret", ""), "orchestrator-database")? && lacks(&doc(out, "Secret", ""), "orchestrator-database")?));
    plan.require(spec(&[
        "--set",
        "database.external.enabled=true",
        "--set",
        "database.external.existingSecret=orchestrator-database",
        "--set",
        "chat.enabled=false",
        "--set",
        "database.external.uriKey=jdbc",
    ]));
    plan.check(
        "external: another key is the one mounted",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=orchestrator-database",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.external.uriKey=jdbc",
        ]),
        |out| {
            Ok(
                has(out, "^              - key: jdbc$")?
                    && has(out, "^                path: uri$")?,
            )
        },
    );
    plan.runs(
        "external: the configuration still names the file, and holds no URL",
        vec![
            spec(&[
                "--set",
                "database.external.enabled=true",
                "--set",
                "database.external.existingSecret=orchestrator-database",
                "--set",
                "chat.enabled=false",
            ]),
            spec(&[
                "--set",
                "database.external.enabled=true",
                "--set",
                "database.external.existingSecret=orchestrator-database",
                "--set",
                "chat.enabled=false",
                "--set",
                "database.external.uriKey=jdbc",
            ]),
        ],
        |r| {
            Ok(has(&r[0].out, r"url: \{ file: /run/secrets/db/uri \}")?
                && lacks(&r[1].out, r"postgres(ql)?://")?)
        },
    );
    plan.refused_says(
        "database.external.existingSecret must be the name of a Secret",
        "external, no Secret named",
        spec(&["--set", "database.external.enabled=true"]),
    );
    plan.refused_says(
        "database.external.existingSecret must be the name of a Secret",
        "external, a Secret name with an upper-case letter",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=Orchestrator_DB",
        ]),
    );
    plan.refused_says(
        "database.external.uriKey must be a Secret key",
        "external, a key with a slash",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=x",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.external.uriKey=a/b",
        ]),
    );
    plan.refused_says(
        "database.external.enabled must be true or false",
        "external.enabled as the string true",
        spec(&["--set-string", "database.external.enabled=true"]),
    );
    plan.refused_says(
        "needs database.pooler.enabled: false",
        "external with the pooler",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=x",
            "--set",
            "chat.enabled=false",
            "--set",
            "database.pooler.enabled=true",
        ]),
    );
    plan.refused_says(
        "needs backup.enabled: false",
        "external with the backups",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=x",
            "--set",
            "chat.enabled=false",
            "-f",
            &file("tests/backup.values.yaml"),
        ]),
    );
    plan.refused_says(
        "needs chat.enabled: false",
        "external with the chat agent",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=x",
        ]),
    );
    plan.refused_says(
        "needs sharedDatabase.coders empty",
        "external with a shared coder database",
        spec(&[
            "--set",
            "database.external.enabled=true",
            "--set",
            "database.external.existingSecret=x",
            "--set",
            "chat.enabled=false",
            "--set",
            "sharedDatabase.coder.enabled=true",
        ]),
    );
}
