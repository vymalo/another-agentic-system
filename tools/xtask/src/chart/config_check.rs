//! `chart config-check`: the chart's rendered configuration passes the binary's own `--check`
//! (docs/api/config.md).
//!
//! `cargo xtask chart render-check` proves what the chart renders; this proves that what it renders is a file the
//! orchestrator accepts: the `config.yaml` of the ConfigMap is written out, every `{ file: ... }` of
//! the deployment's Secret volume is pointed at a dummy file of the right shape, the agents'
//! `tokenEnv` variables are set to dummy bearers, and the binary loads it, resolves the references
//! and prints every error: exit 0, or 78 with the list.
//!
//!     ORCH_BIN=./orchestrator/target/debug/orchestrator cargo xtask chart config-check
//!
//! The default render is checked first, then one render per feature in `CASES` that the default
//! leaves off (the GitHub link on each lease backend, the lease Redis CA, `person`, the account erase and
//! the service that may ask for it); every render must pass.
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
const SECRETS: [(&str, &str); 21] = [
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
    (
        "orchestrator/user-secrets-key-k1",
        "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff\n",
    ),
    (
        "orchestrator/artifacts-s3-access-key-id",
        "CHECKACCESSKEYID\n",
    ),
    (
        "orchestrator/artifacts-s3-secret-access-key",
        "check-s3-secret-access-key-0123456789abcdef\n",
    ),
    (
        "orchestrator/links-github-client-secret",
        "check-github-client-secret-0123456789abcdef\n",
    ),
    (
        "orchestrator/links-github-lease-redis-url",
        "redis://check:check@redis.example.invalid:6379/0\n",
    ),
    (
        "orchestrator/person-subject-key",
        "check-person-subject-key-0123456789abcdef\n",
    ),
    (
        "orchestrator/person-signing-k1",
        "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f\n-----END PRIVATE KEY-----\n",
    ),
    (
        "orchestrator/messages-signing-key",
        "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f\n-----END PRIVATE KEY-----\n",
    ),
    (
        "orchestrator/person-signing-k0",
        "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEICAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4/\n-----END PRIVATE KEY-----\n",
    ),
    (
        "orchestrator/person-lease-coder",
        "check-person-lease-coder-0123456789abcdef\n",
    ),
    (
        "orchestrator/internal-token",
        "check-internal-token-0123456789abcdef\n",
    ),
    (
        "orchestrator/internal-agent-coder-token",
        "check-internal-agent-coder-token-0123456789abcdef\n",
    ),
    (
        "orchestrator/internal-eraser-token",
        "check-internal-eraser-token-0123456789abcdef\n",
    ),
    (
        "orchestrator/internal-blocker-token",
        "check-internal-blocker-token-0123456789abcdef\n",
    ),
    (
        "orchestrator/internal-report-reader-token",
        "check-internal-report-reader-token-0123456789abcdef\n",
    ),
    (
        "orchestrator/internal-project-reader-token",
        "check-internal-project-reader-token-0123456789abcdef\n",
    ),
    (
        "orchestrator/signup-hook-secret",
        "check-signup-hook-secret-0123456789abcdef\n",
    ),
    (
        "lease-redis-ca/ca.pem",
        "-----BEGIN CERTIFICATE-----\nY2hlY2stZHVtbXktY2E=\n-----END CERTIFICATE-----\n",
    ),
];

/// One render of the chart: the default one, then one per feature that the default leaves off.
/// `values` are files of `deploy/chart/tests/` layered over the base (as `cargo xtask chart render-check` does);
/// `sets` are `--set` pairs for what a values file cannot hold alone.
struct Case {
    name: &'static str,
    values: &'static [&'static str],
    sets: &'static [&'static str],
}

const CASES: [Case; 15] = [
    Case {
        name: "default",
        values: &[],
        sets: &[],
    },
    Case {
        name: "links.github on (memory backend)",
        values: &["links-github.values.yaml"],
        sets: &[],
    },
    Case {
        name: "links.github on, two replicas (postgres backend)",
        values: &["links-github.values.yaml", "rustfs.values.yaml"],
        sets: &["orchestrator.replicas=2"],
    },
    Case {
        name: "links.github on, redis backend",
        values: &["links-github.values.yaml"],
        sets: &[
            "orchestrator.links.github.leaseRateLimit.backend=redis",
            "orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url",
            "orchestrator.links.github.leaseRateLimit.redis.prefix=lease:",
        ],
    },
    Case {
        name: "links.github and person on",
        values: &["links-github.values.yaml", "person.values.yaml"],
        sets: &[],
    },
    Case {
        name: "links.github on, redis backend with a CA ConfigMap",
        values: &["links-github.values.yaml"],
        sets: &[
            "orchestrator.links.github.leaseRateLimit.backend=redis",
            "orchestrator.links.github.leaseRateLimit.redis.urlProperty=lease_redis_url",
            "orchestrator.links.github.leaseRateLimit.redis.prefix=lease:",
            "orchestrator.links.github.leaseRateLimit.redis.caConfigMap.name=lease-redis-ca",
        ],
    },
    Case {
        name: "account.erase on",
        values: &["account-erase.values.yaml"],
        sets: &[],
    },
    Case {
        name: "internal.eraser on",
        values: &[
            "internal.values.yaml",
            "account-erase.values.yaml",
            "eraser.values.yaml",
        ],
        sets: &[],
    },
    Case {
        name: "killSwitch on, and a service that blocks for staff",
        values: &["internal.values.yaml", "blocker.values.yaml"],
        sets: &[],
    },
    Case {
        name: "a service that lists the answer reports",
        values: &["internal.values.yaml", "report-reader.values.yaml"],
        sets: &[],
    },
    Case {
        name: "shared projects on, and the service that counts their work",
        values: &["internal.values.yaml", "project-reader.values.yaml"],
        sets: &[],
    },
    Case {
        name: "shared projects on alone",
        values: &[],
        sets: &["orchestrator.projects.enabled=true"],
    },
    Case {
        name: "a person's memory on, and read over MCP",
        values: &["links-github.values.yaml", "person.values.yaml"],
        sets: &[
            "orchestrator.memory.enabled=true",
            "orchestrator.surfaces={agui,thread-tools,mcp}",
            "orchestrator.mcp.allowedHosts={api.example.com}",
        ],
    },
    Case {
        name: "signup on, mode verify with its hook",
        values: &["signup.values.yaml"],
        sets: &["orchestrator.signup.hook.timeoutMs=5000"],
    },
    Case {
        name: "a signed server with an address per cloud agent",
        values: &[
            "bff-only.values.yaml",
            "edge-stamp.values.yaml",
            "provisioner.values.yaml",
            "cloud-agents.values.yaml",
            "messages.values.yaml",
        ],
        sets: &[],
    },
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
    let mut failed = false;
    for (i, case) in CASES.iter().enumerate() {
        let dir = tmp.path().join(format!("case-{i}"));
        fs::create_dir_all(&dir)?;
        println!("--   {}", case.name);
        if let Err(e) = check_case(&bin, &chart, &dir, case) {
            if e.downcast_ref::<Exit>().is_none() {
                return Err(e);
            }
            failed = true;
        }
    }
    if failed { Err(Exit(1).into()) } else { Ok(()) }
}

/// Renders the chart for one case and runs `--check` on its configuration, in `dir`.
fn check_case(bin: &str, chart: &Path, dir: &Path, case: &Case) -> Result<()> {
    // The fixture `cargo xtask chart render-check` uses: the netcup values, with mobile links off so the render
    // needs no app identities.
    let mut base = fs::read_to_string(chart.join("examples/netcup.values.yaml"))
        .context("read examples/netcup.values.yaml")?;
    base.push_str("\nmobileAppLinks:\n  enabled: false\n");
    let base_path = dir.join("base.values.yaml");
    fs::write(&base_path, base)?;
    let render = Cmd::new("helm")
        .args(["template", "another-agentic-system"])
        .arg(chart)
        .args(["--namespace", "another-agentic-system", "-f"])
        .arg(&base_path)
        .args(["--kube-version", "1.37.0"]);
    let mut render = render;
    for v in case.values {
        render = render.arg("-f").arg(chart.join("tests").join(v));
    }
    for set in case.sets {
        render = render.arg("--set").arg(set);
    }
    let (code, rendered) = render.output_code()?;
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
    let secrets = dir.join("secrets");
    for (rel, content) in SECRETS {
        let path = secrets.join(rel);
        fs::create_dir_all(path.parent().context("a secret has a directory")?)?;
        fs::write(path, content)?;
    }
    let config = localize(&config, &secrets);
    // A path the rewrite did not know is a key this check must learn: fail loudly rather than let
    // `--check` fail on a missing file the chart would mount.
    let mut left = foreign_file_refs(&config, &dir.to_string_lossy());
    left.extend(foreign_ca_files(&config, &dir.to_string_lossy()));
    if !left.is_empty() {
        println!("FAIL the rendered configuration names a file this check does not provide:");
        println!("{}", left.join("\n"));
        return Err(Exit(1).into());
    }
    let config_path = write_configmap(dir, &config, &agents)?;

    let code = Cmd::new(bin)
        .env(
            "CODER_A2A_TOKEN",
            "check-coder-token-0123456789abcdef0123456789",
        )
        .env(
            "CHAT_A2A_TOKEN",
            "check-chat-token-0123456789abcdef0123456789",
        )
        .env(
            "ACCOUNT_PSEUDONYM_KEY",
            "check-account-pseudonym-key-0123456789abcdef",
        )
        .args(["--check", "--config"])
        .arg(&config_path)
        .status()?;
    if code == 0 {
        println!("ok   the rendered configuration passes --check");
        Ok(())
    } else {
        println!("FAIL the rendered configuration does not pass --check");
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
        // The tool servers are written by `toYaml`: a reference is a block, `file: <path>` on a line of its own.
        out = out.replace(
            &format!("file: /run/secrets/{rel}\n"),
            &format!("file: {}\n", secrets.join(rel).display()),
        );
        out = out.replace(
            &format!("{{ file: /run/secrets/{rel} }}"),
            &format!("{{ file: {} }}", secrets.join(rel).display()),
        );
        // An agent's token is named by a quoted path.
        out = out.replace(
            &format!("{{ file: \"/run/secrets/{rel}\" }}"),
            &format!("{{ file: \"{}\" }}", secrets.join(rel).display()),
        );
        // A mounted CA is a `caFile: "<path>"`, not a `{ file }` reference.
        out = out.replace(
            &format!("caFile: \"/run/secrets/{rel}\""),
            &format!("caFile: \"{}\"", secrets.join(rel).display()),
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
        let block = line.trim();
        if block.starts_with("file: /run/secrets/") && !block.contains(tmp) {
            found.push(block.to_string());
        }
    }
    found
}

/// The `caFile: "..."` lines whose path is not under `tmp`: a mounted CA this check does not provide.
fn foreign_ca_files(config: &str, tmp: &str) -> Vec<String> {
    config
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("caFile:") && !l.contains(tmp))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_render_comes_first_and_every_values_file_exists() {
        assert!(CASES[0].values.is_empty() && CASES[0].sets.is_empty());
        for case in &CASES {
            for v in case.values {
                assert!(chart_dir().join("tests").join(v).is_file(), "{v}");
            }
        }
    }

    #[test]
    fn every_case_has_its_own_name() {
        let mut names: Vec<_> = CASES.iter().map(|c| c.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), CASES.len());
    }

    #[test]
    fn the_feature_secret_files_are_moved_too() {
        let config = "a: { file: /run/secrets/orchestrator/links-github-client-secret }\nb: { file: /run/secrets/orchestrator/links-github-lease-redis-url }\n";
        assert!(foreign_file_refs(&localize(config, Path::new("/t/s")), "/t").is_empty());
    }

    #[test]
    fn a_mounted_ca_and_the_person_keys_are_moved_too() {
        let config = "caFile: \"/run/secrets/lease-redis-ca/ca.pem\"\nk: { file: /run/secrets/orchestrator/person-subject-key }\ns: { file: /run/secrets/orchestrator/person-signing-k1 }\nl: { file: /run/secrets/orchestrator/person-lease-coder }\n";
        let got = localize(config, Path::new("/t/s"));
        assert!(foreign_file_refs(&got, "/t").is_empty());
        assert!(foreign_ca_files(&got, "/t").is_empty());
        assert_eq!(
            foreign_ca_files(config, "/t"),
            ["caFile: \"/run/secrets/lease-redis-ca/ca.pem\""]
        );
    }

    #[test]
    fn the_internal_listeners_tokens_are_moved_too_quoted_or_not() {
        let config = "eraser: { file: /run/secrets/orchestrator/internal-eraser-token }\ncoder: { file: \"/run/secrets/orchestrator/internal-agent-coder-token\" }\n";
        assert_eq!(
            localize(config, Path::new("/t/s")),
            "eraser: { file: /t/s/orchestrator/internal-eraser-token }\ncoder: { file: \"/t/s/orchestrator/internal-agent-coder-token\" }\n"
        );
    }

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
    fn a_reference_written_as_a_block_is_moved_or_reported() {
        let config = "key:\n  file: /run/secrets/orchestrator/messages-signing-key\nbearer:\n  file: /run/secrets/orchestrator/new-key\n";
        let got = localize(config, Path::new("/t/s"));
        assert!(got.contains("  file: /t/s/orchestrator/messages-signing-key\n"));
        assert_eq!(
            foreign_file_refs(&got, "/t"),
            ["file: /run/secrets/orchestrator/new-key"]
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
