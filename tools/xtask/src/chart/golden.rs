//! `chart golden <chat|db|injector|internal>`: from a render on stdin, the documents one golden
//! file of `deploy/chart/tests/golden/` holds (the work of the four `*-objects.sh` filters), without
//! the two labels that move with the chart's own version. `cargo xtask chart render-check` compares the output
//! with the golden; a change to what a golden holds regenerates it, on purpose.

use std::io::{Read, Write};

use anyhow::{Context, Result};
use clap::ValueEnum;

use super::split_lines;

#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Kind {
    /// The chat agent's folder (its ConfigMap) and the checksum of it its pods carry
    Chat,
    /// The CNPG Cluster, every Database and every ExternalSecret of a basic-auth database Secret
    Db,
    /// Every object the model-credential injector adds
    Injector,
    /// The orchestrator's Service and NetworkPolicy of the run routes
    Internal,
}

pub fn run(kind: Kind) -> Result<()> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .context("read the render from standard input")?;
    std::io::stdout()
        .write_all(filter(kind, &input).as_bytes())
        .context("write the documents")
}

/// The line `kind: <one of kinds>` is in the document (a whole line).
fn has_kind(doc: &str, kinds: &[&str]) -> bool {
    doc.lines()
        .any(|l| l.strip_prefix("kind: ").is_some_and(|k| kinds.contains(&k)))
}

/// A line `  name: <lowercase, digits, hyphens>-chat-agent`.
fn is_chat_agent_name(doc: &str) -> bool {
    doc.lines().any(|l| {
        l.strip_prefix("  name: ").is_some_and(|n| {
            n.strip_suffix("-chat-agent").is_some_and(|p| {
                p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            })
        })
    })
}

/// Whether one document (its lines, each ending in a newline) belongs to the golden.
fn wanted(kind: Kind, doc: &str) -> bool {
    match kind {
        Kind::Chat => has_kind(doc, &["ConfigMap"]) && is_chat_agent_name(doc),
        Kind::Db => {
            has_kind(doc, &["Cluster", "Database"])
                || (has_kind(doc, &["ExternalSecret"]) && doc.contains("kubernetes.io/basic-auth"))
        }
        Kind::Injector => doc.contains("app.kubernetes.io/component: injector\n"),
        Kind::Internal => {
            has_kind(doc, &["Service", "NetworkPolicy"])
                && doc.contains("app.kubernetes.io/component: orchestrator\n")
        }
    }
}

/// A label that moves with the chart's own version: four spaces, `helm.sh/chart:` or
/// `app.kubernetes.io/version:`.
fn is_version_label(line: &str) -> bool {
    line.strip_prefix("    ").is_some_and(|r| {
        r.starts_with("helm.sh/chart:") || r.starts_with("app.kubernetes.io/version:")
    })
}

/// The golden's text for a render. The chat's `checksum/agent` line is printed where it is read
/// (not held with its document), as the awk filter printed it.
pub fn filter(kind: Kind, input: &str) -> String {
    let mut out = String::new();
    let mut buf = String::new();
    let flush = |buf: &mut String, out: &mut String| {
        if wanted(kind, buf) {
            out.push_str("---\n");
            out.push_str(buf);
        }
        buf.clear();
    };
    for line in split_lines(input) {
        if line == "---" {
            flush(&mut buf, &mut out);
            continue;
        }
        if kind == Kind::Chat
            && line.trim_start_matches(' ').starts_with("checksum/agent: ")
            && line.starts_with(' ')
        {
            let second = line.split_whitespace().nth(1).unwrap_or("");
            out.push_str("checksum/agent:");
            out.push_str(second);
            out.push('\n');
            continue;
        }
        if is_version_label(line) {
            continue;
        }
        buf.push_str(line);
        buf.push('\n');
    }
    flush(&mut buf, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(kind: &str, extra: &str) -> String {
        format!(
            "kind: {kind}\nmetadata:\n  name: x\n  labels:\n    helm.sh/chart: c-1\n    app.kubernetes.io/version: \"1\"\n{extra}"
        )
    }

    #[test]
    fn the_db_golden_keeps_clusters_databases_and_basic_auth_secrets() {
        let input = format!(
            "---\n{}---\n{}---\n{}---\n{}---\n{}",
            doc("Cluster", ""),
            doc("Database", ""),
            doc("ExternalSecret", "  type: kubernetes.io/basic-auth\n"),
            doc("ExternalSecret", "  type: Opaque\n"),
            doc("Service", ""),
        );
        let want = "---\nkind: Cluster\nmetadata:\n  name: x\n  labels:\n---\nkind: Database\nmetadata:\n  name: x\n  labels:\n---\nkind: ExternalSecret\nmetadata:\n  name: x\n  labels:\n  type: kubernetes.io/basic-auth\n";
        assert_eq!(filter(Kind::Db, &input), want);
    }

    #[test]
    fn the_chat_golden_prints_the_checksum_where_it_is_read() {
        let input = "---\nkind: ConfigMap\nmetadata:\n  name: app-chat-agent\n---\nkind: Deployment\nspec:\n  annotations:\n    checksum/agent: abc123\n---\nkind: ConfigMap\nmetadata:\n  name: app-other\n";
        assert_eq!(
            filter(Kind::Chat, input),
            "---\nkind: ConfigMap\nmetadata:\n  name: app-chat-agent\nchecksum/agent:abc123\n"
        );
    }

    #[test]
    fn the_injector_golden_matches_the_component_label_anywhere_in_the_document() {
        let input = "---\nkind: Gateway\nmetadata:\n  labels:\n    app.kubernetes.io/component: injector\n---\nkind: Gateway\nmetadata:\n  labels:\n    app.kubernetes.io/component: injector-x\n";
        assert_eq!(
            filter(Kind::Injector, input),
            "---\nkind: Gateway\nmetadata:\n  labels:\n    app.kubernetes.io/component: injector\n"
        );
    }

    #[test]
    fn the_internal_golden_keeps_the_service_and_the_policy_of_the_orchestrator() {
        let input = "---\nkind: Service\nmetadata:\n  labels:\n    app.kubernetes.io/component: orchestrator\n---\nkind: Deployment\nmetadata:\n  labels:\n    app.kubernetes.io/component: orchestrator\n---\nkind: NetworkPolicy\nmetadata:\n  labels:\n    app.kubernetes.io/component: web\n";
        assert_eq!(
            filter(Kind::Internal, input),
            "---\nkind: Service\nmetadata:\n  labels:\n    app.kubernetes.io/component: orchestrator\n"
        );
    }

    #[test]
    fn a_name_is_a_chat_agent_only_with_the_plain_characters() {
        assert!(is_chat_agent_name("  name: another-chat-agent\n"));
        assert!(is_chat_agent_name("  name: -chat-agent\n"));
        assert!(!is_chat_agent_name("  name: Another-chat-agent\n"));
        assert!(!is_chat_agent_name("    name: a-chat-agent\n"));
    }
}
