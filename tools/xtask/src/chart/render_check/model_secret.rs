//! The model's address from the AWS secret (`model.baseUrlFromSecret`): off by default, on by values.

use anyhow::{Context, Result};

use super::text::{
    all_in, awk_out, config_of, count, doc, has, images_ok, lacks, literal_secret_env,
    plain_secret_in_config,
};
use super::{Chart, Plan, awk, bare, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    // Off (the default render, which the pinned orchestrator image reads): the address is the value, in the configuration and in
    // the chat agent's environment, and no property of the AWS secret is read for it.
    plan.require(spec(&[]));
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: model.baseUrlFromSecret is false by default",
            move || {
                let values = std::fs::read_to_string(&values).context("read values.yaml")?;
                Ok(awk_out(
                    r#"/^model:/{m=1} m && /^  baseUrlFromSecret:/{print $2; exit}"#,
                    &values,
                )?
                .lines()
                .any(|l| l == "false"))
            },
        );
    }
    plan.check("address off (default): the chat agent's address is a value, and the orchestrator's own endpoint is the gateway's", spec(&[]), |out| { let cfg = &config_of(out, "config.yaml"); has(cfg, r#"^      baseUrl: "https://models.example.invalid/openai/v1"$"#) });
    plan.check(
        "address off (default): no { file } reference to an address anywhere in the configuration",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "model-base-url")
        },
    );
    plan.check(
        "address off (default): the chat agent's MODEL_BASE_URL is a literal value",
        spec(&[]),
        chat_base_url_literal,
    );
    plan.check(
        "address off (default): nothing of the address's property in the render",
        spec(&[]),
        |out| lacks(out, "model_base_url|model-base-url"),
    );
    plan.check(
        "address off (default): the orchestrator's ExternalSecret reads no model property",
        spec(&[]),
        |out| {
            lacks(
                &doc(out, "ExternalSecret", "another-agentic-orchestrator"),
                "property: model_",
            )
        },
    );
    // On: no address in the values, so none in the render; the orchestrator reads a file, the chat agent a Secret.
    plan.require(spec(&[
        "--set",
        "model.baseUrl=",
        "--set",
        "model.baseUrlFromSecret=true",
    ]));
    plan.check(
        "address on: the orchestrator's configuration does not read the address, and has no key",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "model-base-url|apiKey")
        },
    );
    plan.check(
        "address on: the endpoint is still the default and the tasks follow",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^    default:$",
                    r#"^  title: \{ endpoint: default, model: "title" \}$"#,
                ],
            )
        },
    );
    plan.check(
        "address on: no address written in the render (the netcup placeholder is not there)",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| lacks(out, "gateway.example.invalid"),
    );
    plan.check(
        "address on: the chat agent's MODEL_BASE_URL comes from its own Secret, key MODEL_BASE_URL",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        chat_base_url_secret,
    );
    plan.check(
        "address on: the chat agent has no literal MODEL_BASE_URL",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| Ok(!chat_base_url_literal(out)?),
    );
    plan.check(
        "address on: no secret-named variable has a literal value",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| Ok(literal_secret_env(out).is_empty()),
    );
    plan.check(
        "address on: every secret key of the config is still a reference",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "address on: the orchestrator's ExternalSecret reads no model property",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-orchestrator");
            lacks(sec, "model-base-url|model-api-key|property: model_")
        },
    );
    plan.check(
        "address on: the chat agent's ExternalSecret reads the same property as MODEL_BASE_URL",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let sec = &doc(out, "ExternalSecret", "another-agentic-chat");
            all_in(
                sec,
                &[
                    "secretKey: MODEL_BASE_URL$",
                    "property: model_base_url$",
                    "secretKey: MODEL_API_KEY$",
                ],
            )
        },
    );
    plan.check("address on: the chat and browser ExternalSecrets read model_base_url from the AWS secret, and no other does", spec(&["--set", "model.baseUrl=", "--set", "model.baseUrlFromSecret=true"]), |out| { Ok(count(out, "property: model_base_url$", 1)? && count(out, "^kind: ExternalSecret$", 4)?)
});
    plan.check(
        "address on: the orchestrator mounts no model file",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let sec = &doc(out, "Deployment", "another-agentic-orchestrator");
            lacks(sec, "model-base-url|model-api-key")
        },
    );
    plan.check(
        "address on: still no Secret object, still the production configuration",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(out, "^kind: Secret$")?
                && has(cfg, "^  environment: production$")?
                && has(cfg, "^  mode: jwt$")?)
        },
    );
    plan.check(
        "address on: every image is ours by commit or a tag with a digest",
        spec(&[
            "--set",
            "model.baseUrl=",
            "--set",
            "model.baseUrlFromSecret=true",
        ]),
        images_ok,
    );
    plan.runs(
        "address on: the property is a value (a rename is a values change)",
        vec![bare(
            "x",
            "a",
            &[
                "--set",
                "model.baseUrl=",
                "--set",
                "model.baseUrlFromSecret=true",
                "--set",
                "externalSecrets.properties.modelBaseUrl=other_url",
            ],
        )],
        |r| count(&r[0].out, "property: other_url$", 1),
    );
    plan.runs(
        "address on with the chat agent off: nothing reads it (the orchestrator does not)",
        vec![bare(
            "x",
            "a",
            &[
                "--set",
                "model.baseUrl=",
                "--set",
                "model.baseUrlFromSecret=true",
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
            ],
        )],
        |r| count(&r[0].out, "property: model_base_url$", 0),
    );
    plan.runs("address on, ExternalSecrets off: none is rendered, the Deployments still name their Secrets", vec![bare("x", "a", &["--set", "model.baseUrl=", "--set", "model.baseUrlFromSecret=true", "--set", "externalSecrets.enabled=false"])], |r| Ok(r[0].ok && lacks(&r[0].out, "^kind: ExternalSecret$")? && lacks(&r[0].out, "key: model-base-url$")? && has(&r[0].out, "key: MODEL_BASE_URL$")?));
    plan.require(spec(&[]));
}

/// The chat agent's `MODEL_BASE_URL` is a literal value.
fn chat_base_url_literal(render: &str) -> Result<bool> {
    let chat = doc(render, "Deployment", "another-agentic-chat");
    Ok(awk(
        r"/- name: MODEL_BASE_URL$/ { getline; if ($0 ~ /^ *value: /) found = 1 } END { exit found ? 0 : 1 }",
        &chat,
    )?
    .0)
}

/// The chat agent's `MODEL_BASE_URL` is the key of that name in a Secret.
fn chat_base_url_secret(render: &str) -> Result<bool> {
    let chat = doc(render, "Deployment", "another-agentic-chat");
    Ok(awk(
        r"/- name: MODEL_BASE_URL$/ { getline; if ($0 ~ /^ *valueFrom:/) { getline; getline; getline; if ($0 ~ /key: MODEL_BASE_URL$/) found = 1 } } END { exit found ? 0 : 1 }",
        &chat,
    )?
    .0)
}
