//! The keys that are promised to be their own: a lease key, `person.subjectKey`, `push.addressKey` and
//! `signup.hook.secret`. Each is refused when it equals any other secret of the file, whatever section that
//! secret is in, naming both keys and never a value. Every key here is made up.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, lines, load};

const FILE: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
  registry:
    url: https://registry.example.test/agents
    token: { env: REGISTRY_TOKEN }
    agentToken: { env: REGISTRY_AGENT_TOKEN }
server:
  surfaces: [agui, thread-tools, webhook-generic, webhook-github]
  internal:
    token: { env: INTERNAL }
    injector: { env: INJECTOR }
    agents:
      coder: { env: INTERNAL_CODER }
threadTools:
  url: https://orchestrator.example.test
  secret: { env: TOOLS }
  previousSecret: { env: TOOLS_PREVIOUS }
sharing:
  mode: internal
  secret: { env: SHARING }
  previousSecret: { env: SHARING_PREVIOUS }
artifacts:
  store: s3
  s3:
    bucket: files
    region: us-east-1
    accessKeyId: { env: S3_ID }
    secretAccessKey: { env: S3_SECRET }
webhooks:
  generic: { secrets: [{ env: HOOK_GENERIC }] }
  github: { secrets: [{ env: HOOK_GITHUB }] }
toolServers:
  - id: search
    name: Search
    url: https://tools.example.test/mcp
    bearer: { env: TOOL_BEARER }
    headers:
      x-api-key: { env: TOOL_HEADER }
  - id: signed
    name: Signed
    url: https://signed.example.test/mcp
    protocol: '2026-07-28'
    signing:
      key: { env: TOOL_SIGNING }
      audience: https://signed.example.test/mcp
secrets:
  store: pg
  pg:
    current: k1
    keys:
      - { id: k1, key: { env: K1 } }
links:
  github:
    clientId: Iv1.test-only
    clientSecret: { env: GITHUB_CLIENT_SECRET }
    redirectUris: [https://chat.example.test/settings/connections/github]
person:
  issuer: https://orchestrator.example.test
  subjectKey: { env: SUBJECT }
  signing:
    current: k1
    keys:
      - { id: k1, key: { env: PERSON_SIGNING } }
  agents:
    coder: { leaseKey: { env: CODER_LEASE } }
    reviewer: { leaseKey: { env: REVIEWER_LEASE } }
push:
  addressKey: { env: ADDRESS }
  webPush:
    vapidPrivateKey: { env: VAPID }
    subject: mailto:ops@example.test
signup:
  hook:
    url: https://hook.example.test/verify
    secret: { env: SIGNUP_HOOK }
account:
  erase:
    pseudonymKeyEnv: PSEUDONYM
";

const SIGNUP: &str = "signup:\n  hook:\n    url: https://hook.example.test/verify\n    secret: { env: SIGNUP_HOOK }\n";

/// The keys that must be nobody else's, as the variable and the key of the file.
const OWN: [(&str, &str); 5] = [
    ("SUBJECT", "person.subjectKey"),
    ("ADDRESS", "push.addressKey"),
    ("SIGNUP_HOOK", "signup.hook.secret"),
    ("CODER_LEASE", "person.agents.coder.leaseKey"),
    ("REVIEWER_LEASE", "person.agents.reviewer.leaseKey"),
];

/// Every other secret of [`FILE`].
const OTHERS: [(&str, &str); 24] = [
    ("REGISTRY_TOKEN", "agents.registry.token"),
    ("REGISTRY_AGENT_TOKEN", "agents.registry.agentToken"),
    ("INTERNAL", "server.internal.token"),
    ("INJECTOR", "server.internal.injector"),
    ("INTERNAL_CODER", "server.internal.agents.coder"),
    ("TOOLS", "threadTools.secret"),
    ("TOOLS_PREVIOUS", "threadTools.previousSecret"),
    ("SHARING", "sharing.secret"),
    ("SHARING_PREVIOUS", "sharing.previousSecret"),
    ("S3_ID", "artifacts.s3.accessKeyId"),
    ("S3_SECRET", "artifacts.s3.secretAccessKey"),
    ("HOOK_GENERIC", "webhooks.generic.secrets[0]"),
    ("HOOK_GITHUB", "webhooks.github.secrets[0]"),
    ("TOOL_BEARER", "toolServers[0].bearer"),
    ("TOOL_HEADER", "toolServers[0].headers.x-api-key"),
    ("TOOL_SIGNING", "toolServers[1].signing.key"),
    ("K1", "secrets.pg.keys[0].key"),
    ("GITHUB_CLIENT_SECRET", "links.github.clientSecret"),
    ("PERSON_SIGNING", "person.signing.keys[0].key"),
    ("VAPID", "push.webPush.vapidPrivateKey"),
    ("PSEUDONYM", "account.erase.pseudonymKeyEnv"),
    // the three below are checked by their own variants of the file
    ("BAO_TOKEN", "secrets.openbao.token"),
    ("CLIENT_SECRET", "provisioner.credentials.clientSecret"),
    ("METER", "server.internal.meter"),
];

/// A value of its own for `name`, long enough for every rule.
fn value(name: &str) -> String {
    match name {
        "K1" => "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff".to_owned(),
        "VAPID" => "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA".to_owned(),
        "PERSON_SIGNING" | "TOOL_SIGNING" => {
            format!("-----BEGIN PRIVATE KEY-----\ntest-only-{name}\n-----END PRIVATE KEY-----")
        }
        _ => format!("test-only-{name}-0123456789abcdef0123456789abcdef"),
    }
}

/// The variables, with `name` holding what `other` holds.
fn env(clash: Option<(&str, &str)>) -> Fake {
    let mut fake = Fake::default().env("DATABASE_URL", "postgres://u:pw@db/orch");
    for (name, _) in OWN.iter().chain(&OTHERS) {
        fake = fake.env(name, &value(name));
    }
    if let Some((name, other)) = clash {
        fake = fake.env(name, &value(other));
    }
    fake
}

/// The one error of `file` when `own` holds the value of `other`.
fn refused(file: &str, own: (&str, &str), other: (&str, &str)) {
    let errors = lines(load(file, &env(Some((own.0, other.0)))));
    let [line] = errors.as_slice() else {
        panic!("{} = {}: {errors:?}", own.1, other.1);
    };
    assert!(
        line.starts_with(&format!("{}: is the same as {}", own.1, other.1)),
        "{line}"
    );
    assert!(
        !line.contains(&value(other.0)),
        "a value is printed: {line}"
    );
}

#[test]
fn the_file_with_every_key_its_own_loads() {
    if let Err(errors) = load(FILE, &env(None)) {
        panic!("{errors:?}");
    }
}

#[test]
fn a_key_that_must_be_its_own_is_refused_when_any_other_secret_of_the_file_holds_it() {
    for own in OWN {
        for other in &OTHERS[..21] {
            // the pair of the two keys of `push` is reported on the VAPID key, as before this check
            if (own.0, other.0) != ("ADDRESS", "VAPID") {
                refused(FILE, own, *other);
            }
        }
    }
}

#[test]
fn the_vapid_key_is_not_the_address_key() {
    let errors = lines(load(FILE, &env(Some(("ADDRESS", "VAPID")))));
    assert_eq!(
        errors,
        ["push.webPush.vapidPrivateKey: is the same as push.addressKey"]
    );
}

#[test]
fn two_keys_that_must_be_their_own_are_refused_once_on_the_later_one() {
    for (i, own) in OWN.iter().enumerate() {
        for earlier in &OWN[..i] {
            refused(FILE, *own, *earlier);
        }
    }
}

#[test]
fn the_token_of_openbao_is_another_key_too() {
    let file = FILE.replace(
        "  store: pg\n  pg:\n    current: k1\n    keys:\n      - { id: k1, key: { env: K1 } }\n",
        "  store: openbao\n  openbao:\n    address: https://bao.example.test:8200\n    token: { env: BAO_TOKEN }\n",
    );
    for own in OWN {
        refused(&file, own, OTHERS[21]);
    }
}

/// A meter and a provisioner need people named by the provider's `sub`, and a sign-up gate by their e-mail
/// address, so this variant has no `signup`.
#[test]
fn the_meter_and_the_provisioner_have_keys_of_their_own_too() {
    // without the sign-up gate: it needs people named by e-mail, and own keys need `sub`
    let base = FILE.replace(SIGNUP, "");
    let file = format!(
        "{base}\
auth:
  mode: jwt
  jwt:
    issuer: https://issuer.example.test
    audiences: [orchestrator-web]
    userClaim: sub
models:
  endpoints:
    main: {{ baseUrl: 'https://models.example.test/v1' }}
provisioner:
  url: https://platform.example.test
  kinds: [coder]
  forms:
    coder: {{ kind: coder, model: {{ endpoint: main }} }}
  credentials:
    type: dev-oidc
    tokenUrl: https://oidc.example.test/token
    clientId: orchestrator
    clientSecret: {{ env: CLIENT_SECRET }}
    user: dev@example.test
    audience: platform
    roles: ['platform:agents.own']
"
    )
    .replace(SIGNUP, "")
    .replace(
        "    injector: { env: INJECTOR }\n",
        "    injector: { env: INJECTOR }\n    meter: { env: METER }\n",
    );
    for own in OWN.into_iter().filter(|(name, _)| *name != "SIGNUP_HOOK") {
        refused(&file, own, OTHERS[22]);
        refused(&file, own, OTHERS[23]);
    }
}

/// Own model keys add no secret of their own (the vault is reached with the pod's service-account token and the
/// gateway with the orchestrator's leaf), so a file with `ownKeys` on loads when the keys are distinct, and the rule
/// still refuses a reused key with it on.
#[test]
fn with_own_keys_on_distinct_keys_load_and_a_reused_one_is_still_refused() {
    // without the sign-up gate: it needs people named by e-mail, and own keys need `sub`
    let base = FILE.replace(SIGNUP, "");
    let file = format!(
        "{base}\
auth: {{ mode: jwt, jwt: {{ issuer: 'https://idp.example.test/r', audiences: [web], userClaim: sub }} }}
leaf: {{ source: files, chainFile: /etc/leaf/chain.pem, keyFile: /etc/leaf/key.pem }}
ownKeys:
  providers: [openai]
  vault: {{ address: 'https://bao.example.test:8200', authRole: orchestrator }}
  gateway: {{ url: 'https://gateway.example.test:8443', audience: 'https://gateway.example.test' }}
"
    );
    if let Err(errors) = load(&file, &env(None)) {
        panic!("{errors:?}");
    }
    refused(&file, OWN[0], OTHERS[5]);
}
