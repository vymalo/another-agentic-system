//! `marketplace` (the skills catalogue): absent, it is off; written, each entry has a plain unique id and a
//! folder; an unknown key is refused naming it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::{Marketplace, MarketplaceSkill};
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
fn absent_the_catalogue_is_off_and_nothing_renders() {
    let valid = load(MINIMAL, &env()).unwrap();
    assert_eq!(valid.config.marketplace, None);
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("marketplace").is_none());
}

#[test]
fn written_it_lists_skills_by_id_and_folder() {
    let body = "marketplace:\n  skills:\n    - { id: pdf-notes, path: /skills/pdf-notes }\n    - { id: sql-review, path: skills/sql }\n";
    let valid = load(&format!("{MINIMAL}{body}"), &env()).unwrap();
    assert_eq!(
        valid.config.marketplace,
        Some(Marketplace {
            skills: vec![
                MarketplaceSkill {
                    id: "pdf-notes".into(),
                    path: "/skills/pdf-notes".into()
                },
                MarketplaceSkill {
                    id: "sql-review".into(),
                    path: "skills/sql".into()
                },
            ]
        })
    );
}

#[test]
fn a_bad_entry_is_refused_naming_its_key() {
    for (body, key) in [
        ("{ id: Bad_Id, path: /s }", "marketplace.skills[0].id"),
        ("{ id: \"\", path: /s }", "marketplace.skills[0].id"),
        ("{ id: ok, path: \"\" }", "marketplace.skills[0].path"),
        ("{ id: ok, path: /s, mode: all }", "marketplace"),
    ] {
        let errors = lines(load(
            &format!("{MINIMAL}marketplace:\n  skills:\n    - {body}\n"),
            &env(),
        ));
        assert!(
            errors.iter().any(|l| l.contains(key)),
            "{body} should be refused naming {key}: {errors:?}"
        );
    }
    let twice = "marketplace:\n  skills:\n    - { id: a, path: /x }\n    - { id: a, path: /y }\n";
    let errors = lines(load(&format!("{MINIMAL}{twice}"), &env()));
    assert!(
        errors
            .iter()
            .any(|l| l.contains("marketplace.skills[1].id")),
        "{errors:?}"
    );
}
