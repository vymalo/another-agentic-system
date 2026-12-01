//! `catalog` (ADR 0117): the section is optional, every key of it is closed, and the file reads into the types the
//! binary builds the catalogue from. The rules that refuse an operator path, credentials or a fragment are the
//! catalogue's own (`orch-api`), so that the process refuses to start naming the key.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use support::{Fake, lines, load};

const MINIMAL: &str = "\
version: 1
database:
  url: { env: DATABASE_URL }
agents:
  file: agents.yaml
";

fn env() -> Fake {
    Fake::default().env("DATABASE_URL", "postgres://u:pw@db/orch")
}

#[test]
fn the_section_is_optional() {
    let valid = load(MINIMAL, &env()).unwrap();
    assert_eq!(valid.config.catalog, None);
}

#[test]
fn the_section_reads_every_key() {
    let yaml = format!(
        "{MINIMAL}catalog:
  baseUrl: https://chat.example.test
  maxAgeSecs: 60
  catalogs: [\"https://other.example.test/.well-known/api-catalog\"]
  apis:
    - anchor: /api
      title: Chat API
      serviceDesc:
        - {{ href: /openapi.json, type: application/openapi+json }}
      serviceDoc:
        - {{ href: \"https://docs.example.test/chat\", type: text/html, title: Guide }}
      status:
        - {{ href: /healthz }}
      serviceMeta:
        - {{ href: /api/public/auth, type: application/json }}
"
    );
    let catalog = load(&yaml, &env()).unwrap().config.catalog.unwrap();
    assert_eq!(
        catalog.base_url.as_deref(),
        Some("https://chat.example.test")
    );
    assert_eq!(catalog.max_age_secs, Some(60));
    assert_eq!(catalog.catalogs.len(), 1);
    let apis = catalog.apis.unwrap();
    assert_eq!(apis[0].anchor, "/api");
    assert_eq!(apis[0].service_doc[0].title.as_deref(), Some("Guide"));
    assert_eq!(apis[0].status[0].media_type, None);
}

#[test]
fn an_unknown_key_a_missing_status_and_a_bad_age_are_refused_naming_the_key() {
    for (block, key) in [
        (
            "catalog:\n  baseUrl: https://a.example.test\n  apiz: []\n",
            "catalog.apiz",
        ),
        (
            "catalog:\n  apis:\n    - anchor: /api\n      title: T\n      serviceDoc: [{ href: /d }]\n",
            "catalog.apis[0].status",
        ),
        ("catalog:\n  maxAgeSecs: 0\n", "catalog.maxAgeSecs"),
        ("catalog:\n  maxAgeSecs: 86401\n", "catalog.maxAgeSecs"),
        ("catalog:\n  apis: []\n", "catalog.apis"),
    ] {
        let text = lines(load(&format!("{MINIMAL}{block}"), &env()));
        assert!(
            text.iter().any(|line| line.contains(key)),
            "{key}: {text:?}"
        );
    }
}
