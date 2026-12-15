//! `memory` (ADR 0091): absent, memory is off and the file loads and renders as before; written,
//! even as `{}`, it is on; an unknown key is refused naming it.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

mod support;

use orch_config::PersonMemory;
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
fn absent_the_switch_is_off_and_nothing_renders() {
    let valid = load(MINIMAL, &env()).unwrap();
    assert_eq!(valid.config.memory, None);
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert!(json.get("memory").is_none());
}

#[test]
fn written_empty_it_is_on() {
    let valid = load(&format!("{MINIMAL}memory: {{}}\n"), &env()).unwrap();
    assert_eq!(valid.config.memory, Some(PersonMemory::default()));
    let json = serde_json::to_value(valid.config.effective()).unwrap();
    assert_eq!(json.get("memory"), Some(&serde_json::json!({})));
}

#[test]
fn an_unknown_key_is_refused_naming_it() {
    for body in ["memory: { mode: all }\n", "memory: on\n", "memory: 1\n"] {
        let errors = lines(load(&format!("{MINIMAL}{body}"), &env()));
        assert!(
            errors.iter().any(|l| l.contains("memory")),
            "{body} should be refused naming memory: {errors:?}"
        );
    }
}
