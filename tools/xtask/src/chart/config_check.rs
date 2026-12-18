//! `chart config-check`: the chart's rendered configuration passes the binary's own `--check`
//! (docs/api/config.md).
//!
//! `render-check.sh` proves what the chart renders; this proves that what it renders is a file the
//! orchestrator accepts: the `config.yaml` of the ConfigMap is written out, every `{ file: ... }` of
//! the deployment's Secret volume is pointed at a dummy file of the right shape, the agents'
//! `tokenEnv` variables are set to dummy bearers, and the binary loads it, resolves the references
//! and prints every error: exit 0, or 78 with the list.
//!
//!     ORCH_BIN=./orchestrator/target/debug/orchestrator cargo xtask chart config-check
//!
//! Needs helm and the binary (`cargo build -p orchestrator`); it exits 77 without either, so a
//! workflow without a Rust toolchain skips it rather than fails.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use super::{chart_dir, config_block};
use crate::util::{Cmd, Exit, TempDir, is_executable, which};

/// The Secret volume's files, as dummies of the shape each key must have: `(path under the
/// volume, content)`.
const SECRETS: [(&str, &str); 3] = [
    (
        "db/uri",
        "postgresql://check:check@db.example.invalid:5432/orchestrator\n",
    ),
    (
        "orchestrator/model-api-key",
        "sk-check-0123456789abcdef0123456789abcdef\n",
    ),
    (
        "orchestrator/thread-tools-secret",
        "check-thread-tools-secret-0123456789abcdef\n",
    ),
];

pub fn run() -> Result<()> {
    let bin = std::env::var("ORCH_BIN").unwrap_or_default();
    if bin.is_empty() || !is_executable(Path::new(&bin)) {
        eprintln!("SKIP  ORCH_BIN is not set or not executable");
        return Err(Exit(77).into());
    }
    if which("helm").is_none() {
        eprintln!("SKIP  helm is required here");
        return Err(Exit(77).into());
    }
    let chart = chart_dir();
    let tmp = TempDir::new("config-check")?;

    // The fixture `render-check.sh` uses: the netcup values, with mobile links off so the render
    // needs no app identities.
    let mut base = fs::read_to_string(chart.join("examples/netcup.values.yaml"))
        .context("read examples/netcup.values.yaml")?;
    base.push_str("\nmobileAppLinks:\n  enabled: false\n");
    let base_path = tmp.path().join("base.values.yaml");
    fs::write(&base_path, base)?;
    let (code, rendered) = Cmd::new("helm")
        .args(["template", "another-agentic-system"])
        .arg(&chart)
        .args(["--namespace", "another-agentic-system", "-f"])
        .arg(&base_path)
        .args(["--kube-version", "1.37.0"])
        .output_code()?;
    if code != 0 {
        println!("FAIL the chart did not render");
        return Err(Exit(1).into());
    }

    let config = config_block(&rendered, "config.yaml");
    if config.is_empty() {
        println!("FAIL the ConfigMap has no config.yaml");
        return Err(Exit(1).into());
    }
    let agents = config_block(&rendered, "agents.yaml");
    if agents.is_empty() {
        println!("FAIL the ConfigMap has no agents.yaml");
        return Err(Exit(1).into());
    }

    // The paths are the deployment's (`/run/secrets/...`), which a test may not write: the config
    // is rewritten to this directory instead, so what is checked is the file's own rules, not a
    // mount.
    let secrets = tmp.path().join("secrets");
    for (rel, content) in SECRETS {
        let path = secrets.join(rel);
        fs::create_dir_all(path.parent().context("a secret has a directory")?)?;
        fs::write(path, content)?;
    }
    let config = localize(&config, &secrets);
    // A path the rewrite did not know is a key this check must learn: fail loudly rather than let
    // `--check` fail on a missing file the chart would mount.
    let left = foreign_file_refs(&config, &tmp.path().to_string_lossy());
    if !left.is_empty() {
        println!("FAIL the rendered configuration names a file this check does not provide:");
        println!("{}", left.join("\n"));
        return Err(Exit(1).into());
    }
    let config_path = write_configmap(tmp.path(), &config, &agents)?;

    let code = Cmd::new(&bin)
        .env(
            "CODER_A2A_TOKEN",
            "check-coder-token-0123456789abcdef0123456789",
        )
        .env(
            "CHAT_A2A_TOKEN",
            "check-chat-token-0123456789abcdef0123456789",
        )
        .args(["--check", "--config"])
        .arg(&config_path)
        .status()?;
    if code == 0 {
        println!("ok   the chart's rendered configuration passes --check");
        Ok(())
    } else {
        println!("FAIL the chart's rendered configuration does not pass --check");
        Err(Exit(1).into())
    }
}

/// Writes the ConfigMap's two files side by side, as the deployment mounts them: `config.yaml`
/// names `agents.yaml` by a path relative to itself, so `--check` reads both. Returns the config's path.
fn write_configmap(dir: &Path, config: &str, agents: &str) -> Result<std::path::PathBuf> {
    let config_path = dir.join("config.yaml");
    fs::write(&config_path, config)?;
    fs::write(dir.join("agents.yaml"), agents)?;
    Ok(config_path)
}

/// Points each known `{ file: /run/secrets/<rel> }` at the same file under `secrets`.
fn localize(config: &str, secrets: &Path) -> String {
    let mut out = config.to_string();
    for (rel, _) in SECRETS {
        out = out.replace(
            &format!("{{ file: /run/secrets/{rel} }}"),
            &format!("{{ file: {} }}", secrets.join(rel).display()),
        );
    }
    out
}

/// The `{ file: ... }` references that do not point under `tmp`.
fn foreign_file_refs(config: &str, tmp: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in config.lines() {
        let mut rest = line;
        while let Some(at) = rest.find("{ file: ") {
            let tail = &rest[at..];
            let Some(close) = tail.find('}') else { break };
            let candidate = &tail[..=close];
            if candidate[8..close].ends_with(' ') && !candidate.contains(tmp) {
                found.push(candidate.to_string());
            }
            rest = &tail[close + 1..];
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_secret_files_are_moved_under_the_check_directory() {
        let config = "url: { file: /run/secrets/db/uri }\nkey: { file: /run/secrets/orchestrator/model-api-key }\n";
        let got = localize(config, Path::new("/t/secrets"));
        assert_eq!(
            got,
            "url: { file: /t/secrets/db/uri }\nkey: { file: /t/secrets/orchestrator/model-api-key }\n"
        );
        assert!(foreign_file_refs(&got, "/t").is_empty());
    }

    #[test]
    fn the_check_directory_holds_the_config_and_the_agents_it_names() {
        let dir = TempDir::new("config-check-test").unwrap();
        let config =
            write_configmap(dir.path(), "agents:\n  file: agents.yaml\n", "agents: []\n").unwrap();
        assert_eq!(config, dir.path().join("config.yaml"));
        assert_eq!(
            fs::read_to_string(dir.path().join("agents.yaml")).unwrap(),
            "agents: []\n"
        );
    }

    #[test]
    fn a_file_the_check_does_not_provide_is_reported() {
        let config =
            "a: { file: /t/secrets/db/uri }\nb: { file: /run/secrets/orchestrator/new-key }\n";
        assert_eq!(
            foreign_file_refs(config, "/t"),
            ["{ file: /run/secrets/orchestrator/new-key }"]
        );
    }
}
