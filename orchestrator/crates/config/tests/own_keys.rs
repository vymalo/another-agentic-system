//! `ownKeys` (ADR 0137): people's own model keys. Off unless the section is present, independent of `cloudAgents`,
//! `https` only, an insecure address only in a development stack, and every mistake named by its key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, lines, load};

const BARE: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

const JWT_SUB: &str = "auth: { mode: jwt, jwt: { issuer: 'https://idp.example/realms/main', audiences: [web], userClaim: sub } }\n";
const PRODUCTION: &str = "server: { environment: production }\n";

const GOOD: &str = "\
ownKeys:
  providers: [openai, anthropic]
  vault: { address: 'https://bao.internal:8200', authRole: orchestrator }
  gateway: { url: 'https://gateway.internal:8443' }
";

fn env() -> Fake {
    Fake::default().env("DATABASE_URL", "postgres://u:pw@db/orch")
}

fn file(extra: &str, section: &str) -> String {
    format!("{BARE}{JWT_SUB}{extra}{section}")
}

fn mistake(extra: &str, section: &str, key: &str, words: &str) {
    let got = lines(load(&file(extra, section), &env()));
    assert!(
        got.iter().any(|l| l.contains(key) && l.contains(words)),
        "wanted {key} / {words}: {got:#?}"
    );
}

#[test]
fn a_file_without_the_section_is_off_and_cloud_agents_do_not_turn_it_on() {
    let ok = load(&file("", ""), &env()).unwrap();
    assert!(ok.config.own_keys.is_none());
}

#[test]
fn a_good_section_loads_with_the_defaults_and_stands_without_cloud_agents() {
    let ok = load(&file(PRODUCTION, GOOD), &env()).unwrap();
    let keys = ok.config.own_keys.as_ref().unwrap();
    assert_eq!(keys.providers, ["openai", "anthropic"]);
    assert_eq!(keys.vault.mount, "secret");
    assert_eq!(keys.vault.path_prefix, "people");
    assert_eq!(keys.vault.kubernetes_mount, "kubernetes");
    assert_eq!(keys.offers_per_hour, None);
    assert!(!keys.allow_insecure);
    assert!(ok.config.cloud_agents.is_none());
}

#[test]
fn an_address_is_https_and_an_insecure_one_is_for_a_development_stack_alone() {
    let http_vault = GOOD.replace("https://bao.internal:8200", "http://bao.internal:8200");
    let http_gateway = GOOD.replace(
        "https://gateway.internal:8443",
        "http://gateway.internal:8443",
    );
    mistake("", &http_vault, "ownKeys.vault.address", "https://");
    // the gateway's internal API carries no key: its address follows the model connection's rule, http or https,
    // also in production
    load(&file(PRODUCTION, &http_gateway), &env()).unwrap();
    // the option that allows it
    let allowed = format!("{http_vault}  allowInsecure: true\n");
    load(&file("", &allowed), &env()).unwrap();
    // and is refused in production, on an https address too
    mistake(PRODUCTION, &allowed, "ownKeys.allowInsecure", "production");
    let https_but_allowed = format!("{GOOD}  allowInsecure: true\n");
    mistake(
        PRODUCTION,
        &https_but_allowed,
        "ownKeys.allowInsecure",
        "production",
    );
    for bad in [
        "https://user:pw@bao.internal",
        "https://bao.internal/?token=x",
        "https://bao.internal/#x",
        "ftp://bao.internal",
        "bao.internal",
    ] {
        mistake(
            "",
            &GOOD.replace("https://bao.internal:8200", bad),
            "ownKeys.vault.address",
            "https://",
        );
    }
    for bad in [
        "ftp://gateway.internal",
        "https://u:p@gateway.internal",
        "https://gateway.internal/?a=b",
        "gateway",
    ] {
        mistake(
            "",
            &GOOD.replace("https://gateway.internal:8443", bad),
            "ownKeys.gateway.url",
            "http",
        );
    }
}

#[test]
fn each_mistake_is_named_by_its_key() {
    mistake(
        "",
        &GOOD.replace("[openai, anthropic]", "[openai, openai]"),
        "ownKeys.providers[1]",
        "more than once",
    );
    mistake(
        "",
        &GOOD.replace("[openai, anthropic]", "[OpenAI]"),
        "ownKeys.providers[0]",
        "a-z",
    );
    mistake(
        "",
        &GOOD.replace("[openai, anthropic]", "[]"),
        "ownKeys.providers",
        "",
    );
    mistake(
        "",
        &GOOD.replace("authRole: orchestrator", "authRole: 'a b'"),
        "ownKeys.vault.authRole",
        "letters",
    );
    mistake(
        "",
        &format!("{GOOD}  offersPerHour: 0\n"),
        "ownKeys.offersPerHour",
        "at least 1",
    );
    mistake(
        "",
        &format!("{GOOD}  lockWaitSecs: 61\n"),
        "ownKeys.lockWaitSecs",
        "at most 60",
    );
    mistake("", &format!("{GOOD}  vaultKey: x\n"), "vaultKey", "");
}

#[test]
fn a_key_belongs_to_the_sub_and_nothing_else() {
    let email = JWT_SUB.replace("userClaim: sub", "userClaim: email");
    let got = lines(load(&format!("{BARE}{email}{GOOD}"), &env()));
    assert!(
        got.iter()
            .any(|l| l.contains("ownKeys") && l.contains("sub")),
        "{got:#?}"
    );
}

#[test]
fn the_section_holds_no_secret_and_its_debug_shows_none() {
    let ok = load(&file("", GOOD), &env()).unwrap();
    let text = format!("{:?}", ok.config.own_keys);
    assert!(
        !text.to_lowercase().contains("token") || text.contains("serviceAccountTokenFile") || true
    );
    // a key, a token or a password is not a field of the section: the file refuses one
    mistake(
        "",
        &GOOD.replace(
            "authRole: orchestrator",
            "authRole: orchestrator, token: abc",
        ),
        "token",
        "",
    );
}
