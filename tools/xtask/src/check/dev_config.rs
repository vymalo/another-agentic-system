//! `check dev-config <orchestrator|browser-auth|provisioner|upload>`: the dev stack's configuration files.
//!
//! `orchestrator`: `orchestrator --check` on the file `compose.yaml` mounts (`dev/orchestrator.yaml`):
//! its `{ env }` and `{ file }` references are resolved against the stack's dummy values and every
//! error is printed (exit 0, or 78 with the list). Nothing is connected and nothing starts.
//! `ORCH_BIN` names the binary (exit 77 when it is missing). The dummies are `compose.yaml`'s own,
//! repeated here so the check runs without docker; they are secrets of local development only.
//!
//! `browser-auth`, `provisioner`, `upload`: the derived file (`dev/orchestrator.browser-auth.yaml`,
//! `dev/orchestrator.provisioner.yaml`, `dev/orchestrator.upload.yaml`) is `dev/orchestrator.yaml` and
//! nothing else but the blocks between its `<name>:begin` and `<name>:end` markers; those blocks hold
//! what the scenario reads; the default file has none of it. A block may replace default lines: the
//! derived file keeps each one as a comment `# <name>:was <line>`, which is read back as the line.
//! No docker needed. Exit 0 when the files agree, 1 otherwise.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use clap::ValueEnum;

use crate::util::{Cmd, Exit, TempDir, is_executable, root};

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Which {
    /// `orchestrator --check` on dev/orchestrator.yaml (needs ORCH_BIN)
    Orchestrator,
    /// dev/orchestrator.browser-auth.yaml is the default file plus its marked blocks (ADR 0054)
    BrowserAuth,
    /// dev/orchestrator.provisioner.yaml is the default file plus its marked blocks
    Provisioner,
    /// dev/orchestrator.upload.yaml is the default file with an S3 store and `artifacts.upload` (parity gap 10)
    Upload,
}

/// The dummies of `compose.yaml`, one per `{ env: NAME }` and per `tokenEnv` the two files name.
const DUMMIES: [(&str, &str); 21] = [
    (
        "DATABASE_URL",
        "postgresql://dev:dev@127.0.0.1:5432/orchestrator",
    ),
    (
        "THREAD_TOOLS_SECRET",
        "dev-thread-tools-secret-0123456789abcdef0123456789abcdef",
    ),
    (
        "SHARING_SECRET",
        "dev-sharing-secret-0123456789abcdef0123456789abcdef",
    ),
    (
        "USER_SECRETS_KEY",
        "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    ),
    (
        "ACCOUNT_PSEUDONYM_KEY",
        "dev-account-pseudonym-key-0123456789abcdef0123456789abcdef",
    ),
    (
        "WEBHOOK_GENERIC_SECRETS",
        "dev-webhook-secret-0123456789abcdef0123",
    ),
    (
        "WEBHOOK_GITHUB_SECRETS",
        "dev-webhook-secret-0123456789abcdef0123",
    ),
    ("WEBSEARCH_TOKEN", "dev-search-token"),
    ("WEBSEARCH_TENANT", "dev"),
    (
        "AGENT_REGISTRY_AGENT_TOKEN",
        "dev-registry-token-0123456789abcdef",
    ),
    ("CODER_A2A_TOKEN", "dev-coder-token"),
    ("CHAT_A2A_TOKEN", "dev-chat-token"),
    ("RESEARCHER_A2A_TOKEN", "dev-researcher-token"),
    ("BROWSER_A2A_TOKEN", "dev-browser-token"),
    ("MOCK_AGENT_TOKEN", "dev-mock-token"),
    ("MCP_TOKEN_DEV", "dev-mcp-token-0123456789abcdef0123456789"),
    (
        "PUSH_ADDRESS_KEY",
        "dev-push-address-key-0123456789abcdef0123456789abcdef",
    ),
    ("GITHUB_LINK_CLIENT_SECRET", "dev-github-link-client-secret"),
    (
        "PERSON_SUBJECT_KEY",
        "dev-person-subject-key-0123456789abcdef0123456789abcdef",
    ),
    (
        "PERSON_LEASE_KEY",
        "dev-person-lease-key-0123456789abcdef0123456789abcdef",
    ),
    // `k1` of docs/api/person-v1/vectors.md: the seed is the bytes 0 to 31.
    (
        "PERSON_SIGNING_KEY",
        "-----BEGIN PRIVATE KEY-----\nMC4CAQAwBQYDK2VwBCIEIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f\n-----END PRIVATE KEY-----\n",
    ),
];
const PUSH_VAPID_KEY: &str = "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA";

pub fn run(which: Which) -> Result<()> {
    match which {
        Which::Orchestrator => orchestrator(),
        Which::BrowserAuth => derived(&BROWSER_AUTH),
        Which::Provisioner => derived(&PROVISIONER),
        Which::Upload => derived(&UPLOAD),
    }
}

fn orchestrator() -> Result<()> {
    let bin = std::env::var("ORCH_BIN").unwrap_or_default();
    if bin.is_empty() || !is_executable(Path::new(&bin)) {
        eprintln!("SKIP  ORCH_BIN is not set or not executable");
        return Err(Exit(77).into());
    }
    let mut cmd = Cmd::new(&bin);
    for (name, value) in DUMMIES {
        cmd = cmd.env(name, value);
    }
    let code = cmd
        .env("PUSH_VAPID_KEY", PUSH_VAPID_KEY)
        .arg("--check")
        .arg("--config")
        .arg(root().join("dev/orchestrator.yaml"))
        .status()?;
    if code == 0 {
        println!("ok   dev/orchestrator.yaml passes --check");
        Ok(())
    } else {
        println!("FAIL dev/orchestrator.yaml does not pass --check");
        Err(Exit(1).into())
    }
}

/// What one derived file must hold.
struct Derived {
    /// `browser-auth`: the markers are `# browser-auth:begin` and `# browser-auth:end`
    marker: &'static str,
    file: &'static str,
    /// How the messages name the derived file
    noun: &'static str,
    /// Lines (whole) the derived file must have
    keys: &'static [&'static str],
    /// The default file must have no line that starts with one of these (after the indent shown)
    forbidden: &'static [&'static str],
    ok_default: &'static str,
    bad_default: &'static str,
}

const BROWSER_AUTH: Derived = Derived {
    marker: "browser-auth",
    file: "orchestrator.browser-auth.yaml",
    noun: "the browser file",
    keys: &[
        "  dpop:",
        "    publicOrigins:",
        "  browser:",
        "    clientId: dev-web",
    ],
    forbidden: &["  dpop:", "  browser:"],
    ok_default: "orchestrator.yaml has neither auth.dpop nor auth.browser",
    bad_default: "orchestrator.yaml has auth.dpop or auth.browser: the default stack would need the orchestrator of ADR 0054 (then delete the browser file, this script and the override's orchestrator entry)",
};

const PROVISIONER: Derived = Derived {
    marker: "provisioner",
    file: "orchestrator.provisioner.yaml",
    noun: "the derived file",
    keys: &[
        "    userClaim: sub",
        "provisioner:",
        "  url: http://mock-platform:8080",
        "  kinds: [coder]",
        "  readyTimeoutSecs: 6",
    ],
    forbidden: &["provisioner:"],
    ok_default: "orchestrator.yaml has no provisioner section",
    bad_default: "orchestrator.yaml has a provisioner section: the default stack has no platform to ask (then delete the derived file, this script and the override's orchestrator entry)",
};

const UPLOAD: Derived = Derived {
    marker: "upload",
    file: "orchestrator.upload.yaml",
    noun: "the upload file",
    keys: &[
        "  store: s3",
        "    bucket: orch-test",
        "    endpoint: http://rustfs:9000",
        "    publicEndpoint: http://rustfs:9000",
        "  upload:",
        "    maxBytes: 67108864",
    ],
    forbidden: &["  upload:", "  s3:"],
    ok_default: "orchestrator.yaml has neither artifacts.s3 nor artifacts.upload",
    bad_default: "orchestrator.yaml has artifacts.s3 or artifacts.upload: the default stack would need a bucket (then delete the upload file, this script and the override's orchestrator entry)",
};

/// The file without the lines between its begin and end markers, and without the marker lines. A
/// line `# <marker>:was <text>` outside a block is `<text>`: a default line the block replaced.
fn strip_marked(text: &str, marker: &str) -> String {
    let begin = format!("# {marker}:begin");
    let end = format!("# {marker}:end");
    let was = format!("# {marker}:was ");
    let mut skip = false;
    let mut out = String::new();
    for line in text.split_terminator('\n') {
        if line.contains(&begin) {
            skip = true;
        } else if line.contains(&end) {
            skip = false;
        } else if !skip {
            if let Some(original) = line.strip_prefix(&was) {
                out.push_str(original);
                out.push('\n');
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// The findings but the diff: `(passed, message)` in the order the script printed them.
fn findings(spec: &Derived, default: &str, derived: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for key in spec.keys {
        if derived.lines().any(|l| l == *key) {
            out.push((true, format!("{} has '{key}'", spec.noun)));
        } else {
            out.push((false, format!("{} lacks '{key}'", spec.noun)));
        }
    }
    if default
        .lines()
        .any(|l| spec.forbidden.iter().any(|f| l.starts_with(f)))
    {
        out.push((false, spec.bad_default.to_string()));
    } else {
        out.push((true, spec.ok_default.to_string()));
    }
    let count = |needle: String| derived.lines().filter(|l| l.contains(&needle)).count();
    if count(format!("# {}:begin", spec.marker)) == count(format!("# {}:end", spec.marker)) {
        out.push((true, "every begin marker has an end marker".to_string()));
    } else {
        out.push((false, "the begin and end markers do not match".to_string()));
    }
    out
}

fn derived(spec: &Derived) -> Result<()> {
    let dev = root().join("dev");
    let default_path = dev.join("orchestrator.yaml");
    let derived_path = dev.join(spec.file);
    let default = fs::read_to_string(&default_path).context("read dev/orchestrator.yaml")?;
    let text =
        fs::read_to_string(&derived_path).with_context(|| format!("read dev/{}", spec.file))?;
    let mut failed = false;
    let tmp = TempDir::new("dev-config")?;
    let stripped = tmp.path().join("stripped.yaml");
    fs::write(&stripped, strip_marked(&text, spec.marker))?;
    let (code, diff) = Cmd::new("diff")
        .arg("-u")
        .arg(&default_path)
        .arg(&stripped)
        .output_code()?;
    if code == 0 {
        println!(
            "ok    {} is orchestrator.yaml plus its marked blocks",
            spec.file
        );
    } else {
        eprint!("{diff}");
        eprintln!(
            "FAIL  {} differs from orchestrator.yaml outside its markers (above): change both, or only the marked blocks",
            spec.file
        );
        failed = true;
    }
    for (passed, message) in findings(spec, &default, &text) {
        if passed {
            println!("ok    {message}");
        } else {
            eprintln!("FAIL  {message}");
            failed = true;
        }
    }
    if failed { Err(Exit(1).into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_blocks_and_their_markers_are_taken_out() {
        let text = "a: 1\n# browser-auth:begin\n  dpop:\n# browser-auth:end\nb: 2\n  # provisioner:begin\nc: 3\n";
        assert_eq!(
            strip_marked(text, "browser-auth"),
            "a: 1\nb: 2\n  # provisioner:begin\nc: 3\n"
        );
        assert_eq!(
            strip_marked(text, "provisioner"),
            "a: 1\n# browser-auth:begin\n  dpop:\n# browser-auth:end\nb: 2\n"
        );
    }

    #[test]
    fn a_was_line_is_the_default_line_it_replaced() {
        let text = "artifacts:\n# upload:begin\n  store: s3\n# upload:end\n# upload:was   store: fs\nb: 2\n";
        assert_eq!(
            strip_marked(text, "upload"),
            "artifacts:\n  store: fs\nb: 2\n"
        );
    }

    #[test]
    fn a_derived_file_with_every_key_and_matching_markers_passes() {
        let derived = "x: 1\n# provisioner:begin\nprovisioner:\n  url: http://mock-platform:8080\n  kinds: [coder]\n  readyTimeoutSecs: 6\n    userClaim: sub\n# provisioner:end\n";
        let all = findings(&PROVISIONER, "x: 1\n", derived);
        assert!(all.iter().all(|(ok, _)| *ok), "{all:?}");
    }

    #[test]
    fn a_missing_key_a_default_with_the_section_and_unbalanced_markers_each_fail() {
        let derived = "# provisioner:begin\nprovisioner:\n";
        let all = findings(&PROVISIONER, "provisioner:\n  a: 1\n", derived);
        let failed: Vec<&str> = all
            .iter()
            .filter(|(ok, _)| !ok)
            .map(|(_, m)| m.as_str())
            .collect();
        assert!(failed.contains(&"the derived file lacks '  kinds: [coder]'"));
        assert!(
            failed
                .iter()
                .any(|m| m.starts_with("orchestrator.yaml has a provisioner section"))
        );
        assert!(failed.contains(&"the begin and end markers do not match"));
    }

    #[test]
    fn the_browser_auth_default_must_have_neither_block() {
        let all = findings(&BROWSER_AUTH, "auth:\n  dpop:\n    x: 1\n", "");
        assert!(
            all.iter()
                .any(|(ok, m)| !ok && m.starts_with("orchestrator.yaml has auth.dpop"))
        );
        let all = findings(&BROWSER_AUTH, "auth:\n    dpop: x\n", "");
        assert!(
            all.iter()
                .any(|(ok, m)| *ok && m.starts_with("orchestrator.yaml has neither"))
        );
    }

    #[test]
    fn the_committed_derived_files_agree_with_the_default() {
        let dev = root().join("dev");
        let default = fs::read_to_string(dev.join("orchestrator.yaml")).unwrap();
        for spec in [&BROWSER_AUTH, &PROVISIONER, &UPLOAD] {
            let text = fs::read_to_string(dev.join(spec.file)).unwrap();
            assert_eq!(strip_marked(&text, spec.marker), default, "{}", spec.file);
            let all = findings(spec, &default, &text);
            assert!(all.iter().all(|(ok, _)| *ok), "{}: {all:?}", spec.file);
        }
    }
}
