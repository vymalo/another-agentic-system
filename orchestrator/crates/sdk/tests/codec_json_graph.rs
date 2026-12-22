//! `codec-json` off removes `cratestack-codec-json` from orch-sdk's build graph; on (the default) keeps it. Asked of `cargo tree`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::process::Command;

/// Whether `cratestack-codec-json` is in the normal graph of orch-sdk with `features`.
fn has_json_codec(features: &[&str]) -> bool {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = Command::new(cargo)
        .args([
            "tree", "--locked", "-p", "orch-sdk", "-e", "normal", "--prefix", "none",
        ])
        .args(features)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree starts");
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .lines()
        .any(|line| line.starts_with("cratestack-codec-json "))
}

#[test]
fn the_default_graph_keeps_the_json_codec() {
    assert!(has_json_codec(&[]));
}

#[test]
fn codec_json_off_removes_the_json_codec() {
    assert!(!has_json_codec(&[
        "--no-default-features",
        "--features",
        "cbor-field-paths"
    ]));
}
