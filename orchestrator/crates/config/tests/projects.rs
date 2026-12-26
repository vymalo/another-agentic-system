//! `projects` (ADR 0139): absent, shared projects are off and the file loads and renders as before; written,
//! even as `{}`, they are on; an unknown key is refused naming it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::Projects;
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
fn absent_projects_are_off_and_nothing_renders() {
    let valid = load(MINIMAL, &env()).unwrap();
    assert_eq!(valid.config.projects, None);
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("projects").is_none());
}

#[test]
fn written_empty_they_are_on() {
    let valid = load(&format!("{MINIMAL}projects: {{}}\n"), &env()).unwrap();
    assert_eq!(valid.config.projects, Some(Projects::default()));
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json.get("projects"), Some(&serde_json::json!({})));
}

#[test]
fn an_unknown_key_is_refused_naming_it() {
    for body in [
        "projects: { mode: all }\n",
        "projects: on\n",
        "projects: 1\n",
    ] {
        let errors = lines(load(&format!("{MINIMAL}{body}"), &env()));
        assert!(
            errors.iter().any(|l| l.contains("projects")),
            "{body} should be refused naming projects: {errors:?}"
        );
    }
}
