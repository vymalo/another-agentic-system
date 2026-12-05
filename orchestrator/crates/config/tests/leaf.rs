//! `leaf`: the orchestrator's own signing leaf (ADR 0126). The default is no leaf, each source takes its own settings,
//! and a setting of another source is never ignored.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::LeafSourceKind;
use support::{Fake, lines, load};

fn text(leaf: &str) -> String {
    format!(
        "\
version: 1
database:
  url: {{ env: DATABASE_URL }}
agents:
  file: agents.yaml
{leaf}
"
    )
}

fn env() -> Fake {
    Fake::default().env("DATABASE_URL", "postgres://u:pw@db/orch")
}

#[test]
fn without_the_section_there_is_no_leaf() {
    let valid = load(&text(""), &env()).unwrap();
    assert_eq!(valid.config.leaf.source, LeafSourceKind::None);
}

#[test]
fn the_issuer_source_needs_its_url_and_has_its_defaults() {
    let valid = load(
        &text("leaf: { source: issuer, issuerUrl: 'http://idp.idp.svc:8091' }"),
        &env(),
    )
    .unwrap();
    let leaf = &valid.config.leaf;
    assert_eq!(leaf.source, LeafSourceKind::Issuer);
    assert_eq!(leaf.issuer_audience, None);
    assert_eq!(orch_config::DEFAULT_LEAF_AUDIENCE, "another-idp");
    assert_eq!(
        orch_config::DEFAULT_LEAF_TOKEN_PATH,
        "/var/run/secrets/another/issuer/token"
    );
    let errors = lines(load(&text("leaf: { source: issuer }"), &env()));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("leaf.issuerUrl: required with leaf.source issuer"),
        "{errors:?}"
    );
    for bad in ["not a url", "ftp://idp", "http://u:p@idp", "http://idp?x=1"] {
        let errors = lines(load(
            &text(&format!("leaf: {{ source: issuer, issuerUrl: '{bad}' }}")),
            &env(),
        ));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with("leaf.issuerUrl: not an absolute")),
            "{bad}: {errors:?}"
        );
    }
}

#[test]
fn the_files_source_needs_both_files() {
    assert!(
        load(
            &text("leaf: { source: files, chainFile: /c.pem, keyFile: /k.pem }"),
            &env()
        )
        .is_ok()
    );
    let errors = lines(load(&text("leaf: { source: files }"), &env()));
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(
        errors[0].starts_with("leaf.chainFile: required"),
        "{errors:?}"
    );
    assert!(
        errors[1].starts_with("leaf.keyFile: required"),
        "{errors:?}"
    );
}

#[test]
fn a_setting_of_another_source_is_a_problem_and_never_ignored() {
    for (leaf, key) in [
        ("leaf: { keyFile: /k.pem }", "leaf.keyFile"),
        ("leaf: { issuerUrl: 'http://idp' }", "leaf.issuerUrl"),
        (
            "leaf: { source: issuer, issuerUrl: 'http://idp', keyFile: /k }",
            "leaf.keyFile",
        ),
        (
            "leaf: { source: files, chainFile: /c, keyFile: /k, tokenPath: /t }",
            "leaf.tokenPath",
        ),
    ] {
        let errors = lines(load(&text(leaf), &env()));
        assert!(
            errors
                .iter()
                .any(|l| l.starts_with(&format!("{key}: does not fit leaf.source"))),
            "{leaf}: {errors:?}"
        );
    }
}

#[test]
fn an_unknown_source_or_key_is_refused() {
    assert!(load(&text("leaf: { source: pki }"), &env()).is_err());
    assert!(load(&text("leaf: { keyPem: x }"), &env()).is_err());
}
