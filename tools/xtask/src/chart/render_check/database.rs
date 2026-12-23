//! One database cluster, three databases (README.md, "One database cluster"), and several coders,
//! one per GitHub owner (README.md, "Several coders, one per GitHub owner").

use anyhow::{Context, Result};

use crate::chart::golden::{Kind, filter};

use super::text::{
    all_in, awk_out, config_of, count, doc, has, images_ok, lacks, literal_secret_env,
};
use super::{Chart, Plan, awk, bare, grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    // Default (the netcup values): the orchestrator's Cluster, the chat agent's role and database, no coder.
    plan.require(spec(&[]));
    plan.check(
        "db: the Cluster is the orchestrator's, with its own database and owner kept",
        spec(&[]),
        |out| {
            let sec = &doc(out, "Cluster", "another-agentic-db");
            all_in(
                sec,
                &[
                    "^  name: another-agentic-db$",
                    "^      database: orchestrator$",
                    "^      owner: orchestrator$",
                ],
            )
        },
    );
    plan.check(
        "db: no second cluster for the chat agent (the old another-agentic-chat-db is gone)",
        spec(&[]),
        |out| lacks(out, "chat-db"),
    );
    plan.check("db: one managed role, agent, with login, its password from the Secret another-agentic-db-agent", spec(&[]), |out| { let sec = &doc(out, "Cluster", "another-agentic-db"); all_in(sec, &["^      - name: agent$", "^        login: true$", "^          name: another-agentic-db-agent$"]) });
    plan.check(
        "db: no coder role while sharedDatabase.coder is off",
        spec(&[]),
        |out| {
            let sec = &doc(out, "Cluster", "another-agentic-db");
            lacks(sec, "name: coder$")
        },
    );
    plan.check(
        "db: one Database object (agent, owned by agent, on the orchestrator's cluster)",
        spec(&[]),
        |out| {
            Ok(count(out, "^kind: Database$", 1)?
                && all_in(
                    &doc(out, "Database", "another-agentic-db-agent"),
                    &[
                        "^  name: agent$",
                        "^  owner: agent$",
                        "^    name: another-agentic-db$",
                    ],
                )?)
        },
    );
    plan.check("db: the agent role's ExternalSecret makes a basic-auth Secret CNPG reloads, from the AWS property agent_db_password", spec(&[]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-db-agent"); all_in(sec, &["^    name: another-agentic-db-agent$", "^      type: kubernetes.io/basic-auth$", r#"^          cnpg.io/reload: "true"$"#, "^    - secretKey: password$", "^        property: agent_db_password$"]) });
    plan.check("db: the URI is templated from the password and the cluster's read-write Service, never written", spec(&[]), |out| { let sec = &doc(out, "ExternalSecret", "another-agentic-db-agent"); all_in(sec, &[r#"^        uri: "postgresql://agent:\{\{ \.password \| urlquery \}\}@another-agentic-db-rw\.another-agentic-system\.svc:5432/agent"$"#, r#"^        password: "\{\{ \.password \}\}"$"#]) });
    plan.check(
        "db: no connection URI in the render carries a literal password",
        spec(&[]),
        |out| lacks(out, "postgresql://[A-Za-z0-9_-]+:[^{ ]"),
    );
    plan.check(
        "db: no coder Secret, role or database by default",
        spec(&[]),
        |out| lacks(out, "coder-db|^      - name: coder$|db-coder"),
    );
    plan.check(
        "db: the orchestrator still reads its own database from the CNPG app Secret",
        spec(&[]),
        |out| {
            has(
                &doc(out, "Deployment", "another-agentic-orchestrator"),
                "secretName: another-agentic-db-app",
            )
        },
    );
    {
        let values = file("values.yaml");
        plan.plain("db: values.yaml has no chat.database (the chat agent has no cluster, size or storage class of its own)", move || { let values = std::fs::read_to_string(&values).context("read values.yaml")?; Ok(!awk(r#"/^chat:/ { c = 1; next } c && /^[^ #]/ { c = 0 } c && /^  database:/ { f = 1 } END { exit f ? 0 : 1 }"#, &values)?.0) });
    }
    plan.require(spec(&["-f", &file("tests/coder-db.values.yaml")]));
    plan.check("db, coder on: two managed roles, agent and coder, each with login and its own password Secret", spec(&["-f", &file("tests/coder-db.values.yaml")]), |out| { let sec = &doc(out, "Cluster", "another-agentic-db"); Ok(count(sec, "^      - name: (agent|coder)$", 2)? && count(sec, "^        login: true$", 2)? && has(sec, "^          name: another-agentic-db-agent$")? && has(sec, "^          name: coder-db-uri$")?) });
    plan.check(
        "db, coder on: two Database objects, one per role, on the one cluster",
        spec(&["-f", &file("tests/coder-db.values.yaml")]),
        |out| {
            Ok(count(out, "^kind: Database$", 2)?
                && count(out, "^    name: another-agentic-db$", 2)?
                && all_in(
                    &doc(out, "Database", "another-agentic-db-coder"),
                    &["^  name: coder$", "^  owner: coder$"],
                )?)
        },
    );
    plan.check("db, coder on: the coder's Secret coder-db-uri has the key uri to the database coder, from the AWS property coder_db_password", spec(&["-f", &file("tests/coder-db.values.yaml")]), |out| { let sec = &doc(out, "ExternalSecret", "coder-db-uri"); all_in(sec, &["^    name: coder-db-uri$", "^        username: coder$", r#"^        uri: "postgresql://coder:\{\{ \.password \| urlquery \}\}@another-agentic-db-rw\.another-agentic-system\.svc:5432/coder"$"#, "^        property: coder_db_password$"]) });
    plan.check(
        "db, coder on: still no literal password and no Secret object",
        spec(&["-f", &file("tests/coder-db.values.yaml")]),
        |out| lacks(out, r"postgresql://[A-Za-z0-9_-]+:[^{ ]|^kind: Secret$"),
    );
    plan.check(
        "db, coder on: still one Cluster object (three databases, one cluster)",
        spec(&["-f", &file("tests/coder-db.values.yaml")]),
        |out| count(out, "^kind: Cluster$", 1),
    );
    plan.require(spec(&[
        "-f",
        &file("tests/coder-db.values.yaml"),
        "--set",
        "sharedDatabase.coder.secretName=coder-pg",
        "--set",
        "externalSecrets.properties.coderDbPassword=other_pw",
    ]));
    plan.check(
        "db, coder on: the Secret's name and the AWS property are values",
        spec(&[
            "-f",
            &file("tests/coder-db.values.yaml"),
            "--set",
            "sharedDatabase.coder.secretName=coder-pg",
            "--set",
            "externalSecrets.properties.coderDbPassword=other_pw",
        ]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "coder-pg"),
                "property: other_pw$",
            )
        },
    );
    plan.require(spec(&[
        "-f",
        &file("tests/coder-db.values.yaml"),
        "--set",
        "chat.enabled=false",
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
    ]));
    plan.check(
        "db, coder on and the chat agent off: only the coder's role and database remain",
        spec(&[
            "-f",
            &file("tests/coder-db.values.yaml"),
            "--set",
            "chat.enabled=false",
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
        ]),
        |out| {
            Ok(count(out, "^kind: Database$", 1)?
                && lacks(out, "name: agent$|db-agent")?
                && has(out, "^      - name: coder$")?)
        },
    );
    plan.require(spec(&[
        "--set",
        "externalSecrets.enabled=false",
        "-f",
        &file("tests/coder-db.values.yaml"),
    ]));
    plan.check("db, ExternalSecrets off: the roles and databases remain, the Secrets are the deployment's own", spec(&["--set", "externalSecrets.enabled=false", "-f", &file("tests/coder-db.values.yaml")]), |out| { Ok(count(out, "^kind: Database$", 2)? && lacks(out, "^kind: ExternalSecret$")? && has(out, "^          name: coder-db-uri$")?)
});
    plan.require(spec(&[]));
    // Backward compatibility, proven two ways. (1) The documents that make the databases (the Cluster, each Database, each database
    // Secret's ExternalSecret) of the older values are the ones tests/golden/*.yaml hold, rendered from the chart as it was before
    // `sharedDatabase.coders` existed (origin/main at e5da0a4): `sharedDatabase.coder.enabled` still renders exactly as before. A golden is
    // made with `helm template` of that chart through `cargo xtask chart golden db`; it moves only when those documents are meant to.
    plan.require(spec(&[]));
    {
        let golden = file("tests/golden/db-default.yaml");
        plan.check("coders, older values: with sharedDatabase off, the database documents are the golden's, byte for byte", spec(&[]), move |out| db_golden(out, &golden));
    }
    plan.require(spec(&["-f", &file("tests/coder-db.values.yaml")]));
    {
        let golden = file("tests/golden/db-coder.yaml");
        plan.check("coders, older values: with sharedDatabase.coder.enabled, the database documents are the golden's, byte for byte", spec(&["-f", &file("tests/coder-db.values.yaml")]), move |out| db_golden(out, &golden));
    }
    // (2) The new form of the same thing is the same render: the whole of it, not only the databases.
    plan.require(spec(&["--set", "sharedDatabase.coders[0].name=coder"]));
    plan.runs("coders: a list of one entry named coder (secretName and property defaulted) renders the whole chart as sharedDatabase.coder.enabled does", vec![spec(&["--set", "sharedDatabase.coders[0].name=coder"]), spec(&["-f", &file("tests/coder-db.values.yaml")])], |r| Ok(r[1].ok && r[0].out == r[1].out));
    plan.require(spec(&[
        "--set",
        "sharedDatabase.coders[0].name=coder",
        "--set",
        "sharedDatabase.coders[0].secretName=coder-pg",
        "--set",
        "sharedDatabase.coders[0].passwordProperty=other_pw",
    ]));
    plan.check(
        "coders: an entry names its Secret and its AWS property",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coder",
            "--set",
            "sharedDatabase.coders[0].secretName=coder-pg",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=other_pw",
        ]),
        |out| {
            has(
                &doc(out, "ExternalSecret", "coder-pg"),
                "property: other_pw$",
            )
        },
    );
    // Two coders: two roles, two Databases, two Secrets, each with its own name, password property and token.
    plan.require(spec(&["-f", &file("tests/coders.values.yaml")]));
    plan.check("coders, two: three managed roles (agent and the two coders), each with login and a password Secret of its own", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { let sec = &doc(out, "Cluster", "another-agentic-db"); Ok(count(sec, "^      - name: ", 3)? && count(sec, "^        login: true$", 3)? && all_in(sec, &["^      - name: agent$", "^      - name: codervymalo$", "^      - name: coderstephane$", "^          name: another-agentic-db-agent$", "^          name: coder-vymalo-db-uri$", "^          name: coder-stephane-db-uri$"])?) });
    plan.check("coders, two: still one Cluster, and the databases are the chat agent's and the two coders'", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { Ok(count(out, "^kind: Cluster$", 1)? && count(out, "^kind: Database$", 3)?)
});
    plan.check("coders, two: a Database per coder (object another-agentic-db-<name>), owned by its role, on the one cluster", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { two_databases(out) });
    plan.check("coders, two: the first coder's Secret has its own name, role, database and AWS property", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { let sec = &doc(out, "ExternalSecret", "coder-vymalo-db-uri"); all_in(sec, &["^    name: coder-vymalo-db-uri$", "^      type: kubernetes.io/basic-auth$", r#"^          cnpg.io/reload: "true"$"#, "^        username: codervymalo$", r#"^        uri: "postgresql://codervymalo:\{\{ \.password \| urlquery \}\}@another-agentic-db-rw\.another-agentic-system\.svc:5432/codervymalo"$"#, "^        property: coder_vymalo_db_password$"]) });
    plan.check("coders, two: the second coder's Secret has its own name, role, database and AWS property", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { let sec = &doc(out, "ExternalSecret", "coder-stephane-db-uri"); all_in(sec, &["^    name: coder-stephane-db-uri$", "^        username: coderstephane$", r#"^        uri: "postgresql://coderstephane:\{\{ \.password \| urlquery \}\}@another-agentic-db-rw\.another-agentic-system\.svc:5432/coderstephane"$"#, "^        property: coder_stephane_db_password$"]) });
    plan.check(
        "coders, two: no literal password in a URI and no Secret object",
        spec(&["-f", &file("tests/coders.values.yaml")]),
        |out| lacks(out, r"postgresql://[A-Za-z0-9_-]+:[^{ ]|^kind: Secret$"),
    );
    plan.check(
        "coders, two: the two coders' passwords are two different AWS properties",
        spec(&["-f", &file("tests/coders.values.yaml")]),
        |out| {
            count(
                out,
                "^        property: (coder_vymalo_db_password|coder_stephane_db_password)$",
                2,
            )
        },
    );
    plan.check("coders, two: each coder has an A2A token of its own, in the orchestrator's Secret and in its environment", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { Ok(count(out, "^    - secretKey: CODER_(VYMALO|STEPHANE)_A2A_TOKEN$", 2)? && has(out, "^        property: coder_vymalo_a2a_token$")? && has(out, "^        property: coder_stephane_a2a_token$")? && count(out, "^            - name: CODER_(VYMALO|STEPHANE)_A2A_TOKEN$", 2)?)
});
    plan.check("coders, two: the agents file names both coders by card URL and token variable, chat first (the default agent)", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { let cfg = &config_of(out, "agents.yaml"); Ok(count(cfg, "^  *- cardUrl: |^- cardUrl: ", 3)? && all_in(cfg, &[r"cardUrl: http://coder-vymalo\.another-agentic-system\.svc:8080/", r"cardUrl: http://coder-stephane\.another-agentic-system\.svc:8080/", "tokenEnv: CODER_VYMALO_A2A_TOKEN", "tokenEnv: CODER_STEPHANE_A2A_TOKEN"])? && awk_out(r#"/id: /{print $NF; exit}"#, cfg)?.lines().any(|l| l == "chat")) });
    plan.check("coders, two: the roles name the coders: user holds chat and researcher, each coder role only its coder", spec(&["-f", &file("tests/coders.values.yaml")]), |out| { let cfg = &config_of(out, "config.yaml"); Ok(has(&awk_out(r#"/^    coder-vymalo:/{f=1;next} f&&/^    [^ ]/{f=0} f"#, cfg)?, "^ +- coder-vymalo$")? && has(&awk_out(r#"/^    coder-stephane:/{f=1;next} f&&/^    [^ ]/{f=0} f"#, cfg)?, "^ +- coder-stephane$")? && lacks(&awk_out(r#"/^    user:/{f=1;next} f&&/^    [^ ]/{f=0} f"#, cfg)?, r#"coder|"\*""#)?) });
    plan.check(
        "coders, two: every image is pinned",
        spec(&["-f", &file("tests/coders.values.yaml")]),
        images_ok,
    );
    plan.check(
        "coders, two: no secret-named variable has a literal value",
        spec(&["-f", &file("tests/coders.values.yaml")]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.require(spec(&[
        "--set",
        "externalSecrets.enabled=false",
        "-f",
        &file("tests/coders.values.yaml"),
    ]));
    plan.check("coders, two, ExternalSecrets off: the roles and databases remain, the Secrets are the deployment's own", spec(&["--set", "externalSecrets.enabled=false", "-f", &file("tests/coders.values.yaml")]), |out| { Ok(count(out, "^kind: Database$", 3)? && lacks(out, "^kind: ExternalSecret$")? && has(out, "^          name: coder-vymalo-db-uri$")? && has(out, "^          name: coder-stephane-db-uri$")?)
});
    plan.require(spec(&["-f", &file("tests/coders.values.yaml"), "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder-vymalo","name":"V","cardUrl":"http://coder-vymalo.x.svc:8080/c","wire":"a2a","tokenEnv":"CODER_VYMALO_A2A_TOKEN"}]"#]));
    plan.check("coders, two, no chat agent: the coders' roles and databases remain, the agent's go", spec(&["-f", &file("tests/coders.values.yaml"), "--set", "chat.enabled=false", "--set-json", r#"agents=[{"id":"coder-vymalo","name":"V","cardUrl":"http://coder-vymalo.x.svc:8080/c","wire":"a2a","tokenEnv":"CODER_VYMALO_A2A_TOKEN"}]"#]), |out| { Ok(count(out, "^kind: Database$", 2)? && lacks(out, "name: agent$|db-agent")? && has(out, "^      - name: codervymalo$")?)
});
    plan.require(spec(&[]));
    plan.check(
        "coders: none by default (the render has no coder role, database or Secret)",
        spec(&[]),
        |out| lacks(out, "coder-db|coder-vymalo|^      - name: coder|db-coder"),
    );
    plan.refuses(
        "refused: sharedDatabase.coder.enabled beside sharedDatabase.coders",
        spec(&[
            "-f",
            &file("tests/coders.values.yaml"),
            "--set",
            "sharedDatabase.coder.enabled=true",
        ]),
    );
    plan.refuses(
        "refused: a coder named agent (the chat agent's database and role)",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=agent",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses(
        "refused: a coder named like the orchestrator's database",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=orchestrator",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses(
        "refused: a coder named postgres",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=postgres",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses(
        "refused: a coder named twice",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p1",
            "--set",
            "sharedDatabase.coders[1].name=coderone",
            "--set",
            "sharedDatabase.coders[1].passwordProperty=p2",
            "--set",
            "sharedDatabase.coders[1].secretName=other-uri",
        ]),
    );
    plan.refuses(
        "refused: a coder with no name",
        spec(&["--set", "sharedDatabase.coders[0].passwordProperty=p"]),
    );
    plan.refuses(
        "refused: a name with a hyphen (not a Postgres identifier without quotes)",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coder-one",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses(
        "refused: a name with an underscore (not a DNS label)",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coder_one",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses(
        "refused: a name with a capital",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=Coder",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses(
        "refused: a name that starts with a digit",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=1coder",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
        ]),
    );
    plan.refuses("refused: a name that is too long for the Database object", spec(&["--set", "sharedDatabase.coders[0].name=codercodercodercodercodercodercodercodercodercodercodercoder", "--set", "sharedDatabase.coders[0].passwordProperty=p"]));
    plan.refuses(
        "refused: a name that is a number",
        spec(&[
            "--set-json",
            r#"sharedDatabase.coders=[{"name":5,"passwordProperty":"p"}]"#,
        ]),
    );
    plan.refuses(
        "refused: a coder other than coder with no AWS property for its password",
        spec(&["--set", "sharedDatabase.coders[0].name=coderone"]),
    );
    plan.refuses(
        "refused: two coders on one Secret name",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p1",
            "--set",
            "sharedDatabase.coders[0].secretName=same-uri",
            "--set",
            "sharedDatabase.coders[1].name=codertwo",
            "--set",
            "sharedDatabase.coders[1].passwordProperty=p2",
            "--set",
            "sharedDatabase.coders[1].secretName=same-uri",
        ]),
    );
    plan.refuses(
        "refused: two coders on one AWS property (each role has a password of its own)",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=same",
            "--set",
            "sharedDatabase.coders[1].name=codertwo",
            "--set",
            "sharedDatabase.coders[1].passwordProperty=same",
        ]),
    );
    plan.refuses(
        "refused: a coder on the chat agent's password property",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=agent_db_password",
        ]),
    );
    plan.refuses(
        "refused: a coder Secret named like the chat agent's",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
            "--set",
            "sharedDatabase.coders[0].secretName=another-agentic-db-agent",
        ]),
    );
    plan.refuses(
        "refused: a coder Secret name that is not a Secret name",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProperty=p",
            "--set",
            "sharedDatabase.coders[0].secretName=Coder_DB",
        ]),
    );
    plan.refuses(
        "refused: a key that is a typo (it would be ignored)",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coderone",
            "--set",
            "sharedDatabase.coders[0].passwordProp=p",
        ]),
    );
    plan.refuses(
        "refused: an entry that is not a map",
        spec(&["--set", "sharedDatabase.coders={coderone}"]),
    );
    plan.refuses(
        "refused: sharedDatabase.coders as a map",
        spec(&["--set", "sharedDatabase.coders.name=coderone"]),
    );
    plan.accepts(
        "a coder with ExternalSecrets off needs no AWS property (the Secrets are the deployment's)",
        spec(&[
            "--set",
            "externalSecrets.enabled=false",
            "--set",
            "sharedDatabase.coders[0].name=coderone",
        ]),
    );
    plan.accepts(
        "the entry named coder takes externalSecrets.properties.coderDbPassword by default",
        spec(&["--set", "sharedDatabase.coders[0].name=coder"]),
    );
    plan.refuses(
        "refused: the entry named coder with that property emptied",
        spec(&[
            "--set",
            "sharedDatabase.coders[0].name=coder",
            "--set",
            "externalSecrets.properties.coderDbPassword=",
        ]),
    );
    plan.runs(
        "the refusal says which entry and what is wrong (a name that is taken)",
        vec![bare(
            "x",
            "x",
            &[
                "--set",
                "sharedDatabase.coders[0].name=agent",
                "--set",
                "sharedDatabase.coders[0].passwordProperty=p",
            ],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                r"sharedDatabase.coders\[0\] (agent): the name is taken",
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
    plan.runs("the refusal says which entry and what is wrong (a name that is not an identifier)", vec![bare("x", "x", &["--set", "sharedDatabase.coders[0].name=coder-one", "--set", "sharedDatabase.coders[0].passwordProperty=p"])], |r| Ok(grep(&["-q"], r"sharedDatabase.coders\[0\] (coder-one): the name must be a Postgres identifier and a DNS label", &format!("{}{}", r[0].out, r[0].err))?.0));
    plan.runs(
        "the refusal says which entry and what is wrong (a name listed twice)",
        vec![bare(
            "x",
            "x",
            &[
                "--set",
                "sharedDatabase.coders[0].name=coderone",
                "--set",
                "sharedDatabase.coders[0].passwordProperty=p1",
                "--set",
                "sharedDatabase.coders[1].name=coderone",
                "--set",
                "sharedDatabase.coders[1].passwordProperty=p2",
                "--set",
                "sharedDatabase.coders[1].secretName=o-uri",
            ],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                r"sharedDatabase.coders\[1\] (coderone): the name is listed twice",
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
    plan.runs(
        "the refusal of both keys names both",
        vec![bare(
            "x",
            "x",
            &[
                "-f",
                &file("tests/coders.values.yaml"),
                "--set",
                "sharedDatabase.coder.enabled=true",
            ],
        )],
        |r| {
            Ok(grep(
                &["-q"],
                r"sharedDatabase.coder.enabled and sharedDatabase.coders are both set",
                &format!("{}{}", r[0].out, r[0].err),
            )?
            .0)
        },
    );
}

/// The documents of `render` that make the databases are the golden's, byte for byte
/// (`cargo xtask chart golden db`).
fn db_golden(render: &str, golden: &str) -> Result<bool> {
    let golden = std::fs::read(golden).with_context(|| format!("read {golden}"))?;
    Ok(filter(Kind::Db, render).as_bytes() == golden)
}

/// A Database object per coder, owned by its role, on the one cluster.
fn two_databases(render: &str) -> Result<bool> {
    for name in ["codervymalo", "coderstephane"] {
        let database = doc(render, "Database", &format!("another-agentic-db-{name}"));
        let patterns = [
            format!("^  name: {name}$"),
            format!("^  owner: {name}$"),
            "^    name: another-agentic-db$".to_string(),
        ];
        for pattern in patterns {
            if !has(&database, &pattern)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
