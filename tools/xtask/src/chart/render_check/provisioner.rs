//! A person's own agents on the platform, and the provisioner's pod identity.

use super::text::{all_in, awk_out, config_of, count, has, lacks, plain_secret_in_config, read};
use super::{Chart, Plan};
use super::{grep, spec};

pub(super) fn plan(plan: &mut Plan, chart: &Chart) {
    let file = |path: &str| chart.file(path);
    let prov_values = file("tests/provisioner.values.yaml");
    let provid_values = file("tests/provisioner-identity.values.yaml");
    plan.require(spec(&[]));
    plan.check(
        "provisioner off by default: the config has no provisioner key at all",
        spec(&[]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            lacks(cfg, "^    provisioner:")
        },
    );
    plan.check(
        "provisioner off by default: nothing of it is in the render",
        spec(&[]),
        |out| lacks(out, "provisioner|aap-operator-api"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.provisioner.url is empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    r#""""#,
                    &awk_out(
                        "/^  provisioner:/{p=1} p && /^    url:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &prov_values]));
    plan.check("provisioner on: the url, the kinds, the forms, the credential and the two bounds are the values'", spec(&["-f", &prov_values]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^provisioner:$", r#"^  url: "https://aap-operator-api.another-agents.svc:443"$"#, "^  kinds:$", r#"^    - "coder"$"#, "^  forms:$", "^  credentials:$", "^    type: openbao-pki$", "^    spiffeId: spiffe://another/orchestrator$", "^  requestTimeoutSecs: 5$", "^  readyTimeoutSecs: 120$"]) });
    plan.check(
        "provisioner on: the form is the platform's own, written as given",
        spec(&["-f", &prov_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^    coder:$",
                    "^      agent:$",
                    "^        kind: folder$",
                    "^      model:$",
                    "^        endpoint: chat-gateway$",
                ],
            )
        },
    );
    plan.check(
        "provisioner on: every secret key of the configuration is still a reference",
        spec(&["-f", &prov_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.check(
        "provisioner on: the kind's agent has its bearer property in the AWS secret",
        spec(&["-f", &prov_values]),
        |out| {
            all_in(
                out,
                &[
                    "^    - secretKey: CODER_A2A_TOKEN$",
                    "^        property: coder_a2a_token$",
                ],
            )
        },
    );
    plan.require(spec(&[
        "-f",
        &prov_values,
        "--set",
        "model.baseUrl=",
        "--set",
        "chat.enabled=false",
    ]));
    plan.check("provisioner on without the chart's model (model.baseUrl empty): the config still has the provisioner", spec(&["-f", &prov_values, "--set", "model.baseUrl=", "--set", "chat.enabled=false"]), |out| { let cfg = &config_of(out, "config.yaml"); all_in(cfg, &["^provisioner:$", r#"^  url: "https://aap-operator-api.another-agents.svc:443"$"#, "^    type: openbao-pki$"]) });
    plan.refuses(
        "refused: a provisioner url that is not https",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.url=http://aap-operator-api.another-agents.svc",
        ]),
    );
    plan.refuses(
        "refused: a provisioner url with a credential",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.url=https://user:pw@aap.example.svc",
        ]),
    );
    plan.refuses(
        "refused: a provisioner with kinds and no url",
        spec(&["--set", "orchestrator.provisioner.kinds={coder}"]),
    );
    plan.refuses(
        "refused: a provisioner kind the orchestrator does not compile",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.kinds={chat}",
        ]),
    );
    plan.refuses(
        "refused: a provisioner kind with no form",
        spec(&[
            "-f",
            &prov_values,
            "--set-json",
            "orchestrator.provisioner.forms={}",
        ]),
    );
    plan.refuses("refused: a provisioner form for a kind that is not in kinds", spec(&["-f", &prov_values, "--set-json", r#"orchestrator.provisioner.forms={"coder":{"agent":{"kind":"folder"}},"chat":{"image":"x"}}"#]));
    plan.refuses(
        "refused: a provisioner kind whose agent the agents file does not name",
        spec(&["-f", &prov_values, "--set", "agents[0].id=other"]),
    );
    plan.refuses(
        "refused: a provisioner keyed by e-mail (no sub)",
        spec(&["-f", &prov_values, "--set", "auth.userClaim=email"]),
    );
    plan.refuses(
        "refused: a provisioner credential that is the development adapter",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.credentials.type=dev-oidc",
        ]),
    );
    plan.refuses(
        "refused: a provisioner credential with no address",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.credentials.address=",
        ]),
    );
    plan.refuses(
        "refused: a provisioner credential with no PKI role",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.credentials.pkiRole=",
        ]),
    );
    plan.require(spec(&[
        "--set",
        "orchestrator.leaf.enabled=false",
        "--set",
        "orchestrator.tasks.baseUrl=",
        "--set",
        "orchestrator.tasks.title.model=",
        "--set",
        "orchestrator.tasks.description.model=",
    ]));
    plan.check("provisioner identity off by default: no projected token (the leaf is off too), no CA mount", spec(&["--set", "orchestrator.leaf.enabled=false", "--set", "orchestrator.tasks.baseUrl=", "--set", "orchestrator.tasks.title.model=", "--set", "orchestrator.tasks.description.model="]), |out| lacks(out, "serviceAccountToken|provisioner-token|provisioner-ca-"));
    plan.check(
        "provisioner identity off by default: the pod still automounts no API token",
        spec(&[
            "--set",
            "orchestrator.leaf.enabled=false",
            "--set",
            "orchestrator.tasks.baseUrl=",
            "--set",
            "orchestrator.tasks.title.model=",
            "--set",
            "orchestrator.tasks.description.model=",
        ]),
        |out| has(out, "^      automountServiceAccountToken: false$"),
    );
    {
        let values = file("values.yaml");
        plan.plain(
            "values.yaml: orchestrator.provisioner.caBundles is empty by default",
            move || {
                let values = read(&values)?;
                Ok(grep(
                    &["-qx"],
                    r#"\[\]"#,
                    &awk_out(
                        "/^  provisioner:/{p=1} p && /^    caBundles:/{print $2; exit}",
                        &values,
                    )?,
                )?
                .0)
            },
        );
    }
    plan.require(spec(&["-f", &prov_values]));
    plan.check("provisioner on, no CA: the orchestrator runs as the service account 'orchestrator', never automounting the API token", spec(&["-f", &prov_values]), |out| all_in(out, &["^      automountServiceAccountToken: false$", r#"^      serviceAccountName: "orchestrator"$"#]));
    plan.check(
        "provisioner on, no CA: the ServiceAccount is made, with automount off",
        spec(&["-f", &prov_values]),
        |out| {
            all_in(
                out,
                &[
                    "^kind: ServiceAccount$",
                    r#"^  name: "orchestrator"$"#,
                    "^automountServiceAccountToken: false$",
                ],
            )
        },
    );
    plan.check("provisioner on, no CA: one projected token for the audience 'openbao' at the path the configuration reads", spec(&["-f", &prov_values]), |out| all_in(out, &["^        - name: provisioner-token$", r#"^                  audience: "openbao"$"#, "^                  expirationSeconds: 3600$", "^                  path: token$", "^              mountPath: /var/run/secrets/provisioner-openbao$"]));
    plan.check(
        "provisioner on, no CA: serviceAccountTokenFile is the projected token's file",
        spec(&["-f", &prov_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &["^    serviceAccountTokenFile: /var/run/secrets/provisioner-openbao/token$"],
            )
        },
    );
    plan.check(
        "provisioner on, no CA: no CA volume and no caFile",
        spec(&["-f", &prov_values]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(lacks(out, "provisioner-ca-")? && lacks(cfg, "caFile|serverCaFile")?)
        },
    );
    plan.require(spec(&[
        "--namespace",
        "aas-orchestrator",
        "-f",
        &prov_values,
        "-f",
        &provid_values,
    ]));
    plan.check(
        "provisioner identity on: the config names the two CA files and the token file",
        spec(&[
            "--namespace",
            "aas-orchestrator",
            "-f",
            &prov_values,
            "-f",
            &provid_values,
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            all_in(
                cfg,
                &[
                    "^    caFile: /etc/orchestrator-ca/openbao/ca.crt$",
                    "^    serverCaFile: /etc/orchestrator-ca/platform/ca.crt$",
                    "^    serviceAccountTokenFile: /var/run/secrets/provisioner-openbao/token$",
                ],
            )
        },
    );
    plan.check("provisioner identity on: each CA is mounted at exactly the path the config names (one a ConfigMap, one a Secret)", spec(&["--namespace", "aas-orchestrator", "-f", &prov_values, "-f", &provid_values]), |out| all_in(out, &["^            - name: provisioner-ca-0$", r#"^              mountPath: "/etc/orchestrator-ca/openbao/ca.crt"$"#, "^            - name: provisioner-ca-1$", r#"^              mountPath: "/etc/orchestrator-ca/platform/ca.crt"$"#, r#"^            name: "another-ca-bundle"$"#, r#"^                - key: "openbao-ca.crt"$|^              - key: "openbao-ca.crt"$"#, r#"^            secretName: "platform-listener-ca"$"#]));
    plan.check(
        "provisioner identity on: the CA mounts are read-only subPath files",
        spec(&[
            "--namespace",
            "aas-orchestrator",
            "-f",
            &prov_values,
            "-f",
            &provid_values,
        ]),
        |out| count(out, r#"^              subPath: "ca.crt"$"#, 2),
    );
    plan.check(
        "provisioner identity on: every secret key of the configuration is still a reference",
        spec(&[
            "--namespace",
            "aas-orchestrator",
            "-f",
            &prov_values,
            "-f",
            &provid_values,
        ]),
        |out| {
            let cfg = &config_of(out, "config.yaml");
            Ok(plain_secret_in_config(cfg)?.is_empty())
        },
    );
    plan.require(spec(&[
        "-f",
        &prov_values,
        "--set",
        "orchestrator.serviceAccount.name=aas-orch",
        "--set",
        "orchestrator.serviceAccount.create=false",
        "--set",
        "orchestrator.provisioner.token.audience=bao",
        "--set",
        "orchestrator.provisioner.token.expirationSeconds=900",
    ]));
    plan.check("provisioner identity: the name, the audience and the lifetime are settable, and create=false renders no ServiceAccount", spec(&["-f", &prov_values, "--set", "orchestrator.serviceAccount.name=aas-orch", "--set", "orchestrator.serviceAccount.create=false", "--set", "orchestrator.provisioner.token.audience=bao", "--set", "orchestrator.provisioner.token.expirationSeconds=900"]), |out| Ok(has(out, r#"^      serviceAccountName: "aas-orch"$"#)? && has(out, r#"^                  audience: "bao"$"#)? && has(out, "^                  expirationSeconds: 900$")? && lacks(out, "^kind: ServiceAccount$")?));
    plan.refused_says(
        "no orchestrator.provisioner.caBundles entry mounts a file there",
        "a caFile with no mount",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.credentials.caFile=/etc/orchestrator-ca/openbao/ca.crt",
        ]),
    );
    plan.refused_says("no orchestrator.provisioner.caBundles entry mounts a file there", "a serverCaFile with no mount", spec(&["-f", &prov_values, "--set", "orchestrator.provisioner.credentials.serverCaFile=/etc/orchestrator-ca/platform/ca.crt"]));
    plan.refused_says(
        "no orchestrator.provisioner.caBundles entry mounts a file there",
        "a caFile that is not the path of any mount",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.credentials.caFile=/etc/other/ca.crt",
        ]),
    );
    plan.refused_says(
        "no orchestrator.provisioner.caBundles entry mounts a file there",
        "a relative caFile",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.credentials.caFile=openbao/ca.crt",
        ]),
    );
    plan.refused_says(
        "which neither credentials.caFile nor credentials.serverCaFile names",
        "a CA mount nothing reads",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.credentials.serverCaFile=",
        ]),
    );
    plan.refused_says(
        "needs exactly one of configMap and secret",
        "a CA bundle naming both a ConfigMap and a Secret",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.caBundles[0].secret=x",
        ]),
    );
    plan.refused_says(
        "needs exactly one of configMap and secret",
        "a CA bundle naming neither",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.caBundles[0].configMap=",
        ]),
    );
    plan.refused_says(
        "path must be an absolute path to a file",
        "a CA bundle with a relative path",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.caBundles[0].path=ca/ca.crt",
        ]),
    );
    plan.refused_says(
        "path must not contain a '.' or '..' part",
        "a CA bundle path with ..",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.caBundles[0].path=/etc/orchestrator-ca/../x/ca.crt",
        ]),
    );
    plan.refused_says(
        "which the orchestrator pod mounts for something else",
        "a CA bundle over the orchestrator's own config",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.caBundles[0].path=/etc/orchestrator/ca.crt",
            "--set",
            "orchestrator.provisioner.credentials.caFile=/etc/orchestrator/ca.crt",
        ]),
    );
    plan.refused_says(
        "twice",
        "two CA bundles at one path",
        spec(&[
            "-f",
            &prov_values,
            "-f",
            &provid_values,
            "--set",
            "orchestrator.provisioner.caBundles[1].path=/etc/orchestrator-ca/openbao/ca.crt",
            "--set",
            "orchestrator.provisioner.credentials.serverCaFile=/etc/orchestrator-ca/openbao/ca.crt",
        ]),
    );
    plan.refused_says(
        "caBundles are set",
        "CA bundles with no provisioner url",
        spec(&["-f", &provid_values]),
    );
    plan.refused_says("is set by the chart", "a serviceAccountTokenFile of the deployer's", spec(&["-f", &prov_values, "--set", "orchestrator.provisioner.credentials.serviceAccountTokenFile=/var/run/secrets/kubernetes.io/serviceaccount/token"]));
    plan.refused_says(
        "serviceAccount.name must be a DNS-1123 name",
        "a service account name that is not a DNS name",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.serviceAccount.name=Not_A_Name",
        ]),
    );
    plan.refused_says(
        "moved to orchestrator.serviceAccount",
        "the provisioner's old service account key",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.serviceAccount.name=orchestrator",
        ]),
    );
    plan.refused_says(
        "token.expirationSeconds must be 600 to 86400",
        "a projected token that lives 60 seconds",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.token.expirationSeconds=60",
        ]),
    );
    plan.refused_says(
        "token.audience must be one word",
        "an empty token audience",
        spec(&[
            "-f",
            &prov_values,
            "--set",
            "orchestrator.provisioner.token.audience=",
        ]),
    );
}
