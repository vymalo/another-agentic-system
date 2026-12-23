//! `cargo xtask chart <job>`: edits of the Helm chart's values file. Add a variant to `Cmd` and a
//! line to `run`; a job with real code gets its own file under `chart/`.

mod bump_tag;
mod config_check;
mod files_host;
mod golden;
mod print_config;
mod release_pin;
mod render_check;

use std::path::PathBuf;

use anyhow::Result;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum Cmd {
    /// Set `<component>.image.tag` in a values file to a new sha-<7> tag and show the change
    BumpTag {
        /// The values file
        file: PathBuf,
        /// orchestrator, web or webSearch
        component: String,
        /// sha-<7 hex digits>
        tag: String,
    },
    /// Pin the orchestrator and web images of a COPY of the chart by version and digest, for a release
    ReleasePin {
        /// The values file of a copy of the chart (never the file git tracks)
        file: PathBuf,
        /// X.Y.Z, without a leading v
        version: String,
        /// The orchestrator image digest, sha256:...
        orchestrator: String,
        /// The web image digest, sha256:...
        web: String,
    },
    /// The assertions on the rendered chart: every section, or the one named (needs helm, grep, awk, sed, sort and diff)
    RenderCheck {
        #[arg(value_enum)]
        section: Option<render_check::Section>,
    },
    /// The chart's rendered configuration passes the orchestrator's own `--check` (needs helm and ORCH_BIN)
    ConfigCheck,
    /// Runs `orchestrator --print-config` on the configuration the chart renders, with dummy secrets
    PrintConfig {
        /// The values file; several are separated by commas (later ones win)
        values: String,
        /// docker (the image the chart deploys) or bin (a local binary)
        mode: String,
        /// The image, or the path of the binary
        target: String,
        /// `job`: run the command of the migration Job instead
        job: Option<String>,
    },
    /// The files host's Caddyfile, run in the chart's pinned image in front of a stub upstream (needs docker, helm, python3 and curl)
    FilesHostCi,
    /// The files host proven on a real RustFS, by hand (needs docker compose, helm, node, curl, openssl and sha256sum)
    FilesHostProof,
    /// From a render on stdin, the documents one golden file holds, without the labels that move with the chart's version
    Golden {
        /// chat, db, injector or internal
        #[arg(value_enum)]
        kind: golden::Kind,
    },
}

pub fn run(cmd: Cmd) -> Result<()> {
    match cmd {
        Cmd::BumpTag {
            file,
            component,
            tag,
        } => bump_tag::run(&file, &component, &tag),
        Cmd::ReleasePin {
            file,
            version,
            orchestrator,
            web,
        } => release_pin::run(&file, &version, &orchestrator, &web),
        Cmd::RenderCheck { section } => render_check::run(section),
        Cmd::ConfigCheck => config_check::run(),
        Cmd::PrintConfig {
            values,
            mode,
            target,
            job,
        } => print_config::run(&values, &mode, &target, job.as_deref()),
        Cmd::Golden { kind } => golden::run(kind),
        Cmd::FilesHostCi => files_host::ci::run(),
        Cmd::FilesHostProof => files_host::proof::run(),
    }
}

/// The injector objects of a render: what `chart golden injector` prints, for a caller in this crate.
pub fn golden_filter_injector(render: &str) -> String {
    golden::filter(golden::Kind::Injector, render)
}

/// A line that starts a top-level key: it has a first character, and it is not a space or `#`.
fn is_top_level(line: &str) -> bool {
    line.chars().next().is_some_and(|c| c != ' ' && c != '#')
}

/// A line that starts a key one level down: two spaces, then a character that is not a space or `#`.
fn is_second_level(line: &str) -> bool {
    line.strip_prefix("  ")
        .and_then(|r| r.chars().next())
        .is_some_and(|c| c != ' ' && c != '#')
}

/// The lines of a file as awk reads them, split at `\n` only and without it.
fn split_lines(text: &str) -> Vec<&str> {
    text.split_terminator('\n').collect()
}

/// Lines joined as awk prints them: each ends with a newline.
fn join_lines(lines: &[String]) -> String {
    let mut out = String::new();
    for l in lines {
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// The text of one literal-block key of a rendered ConfigMap (`  config.yaml: |`), with the four
/// spaces of the block removed: what the shell scripts took with awk. The block ends at the next
/// key two spaces in, or at a `---`.
fn config_block(text: &str, key: &str) -> String {
    let head = format!("  {key}: |");
    let mut on = false;
    let mut out = String::new();
    for line in split_lines(text) {
        if line == head {
            on = true;
            continue;
        }
        if on && (line.starts_with("---") || is_second_level_any(line)) {
            on = false;
        }
        if on {
            out.push_str(line.strip_prefix("    ").unwrap_or(line));
            out.push('\n');
        }
    }
    out
}

/// Two spaces, then a character that is not a space (awk's `/^  [^ ]/`).
fn is_second_level_any(line: &str) -> bool {
    line.strip_prefix("  ")
        .and_then(|r| r.chars().next())
        .is_some_and(|c| c != ' ')
}

/// The text without one top-level section (`key:` and the indented lines under it).
fn drop_section(text: &str, key: &str) -> String {
    let head = format!("{key}:");
    let mut skip = false;
    let mut out = String::new();
    for line in split_lines(text) {
        if line == head {
            skip = true;
            continue;
        }
        if skip && line.starts_with(' ') {
            continue;
        }
        skip = false;
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `-f <file>` for each comma-separated values file.
fn values_args(values: &str) -> Vec<String> {
    values
        .split([',', ' ', '\t', '\n'])
        .filter(|v| !v.is_empty())
        .flat_map(|v| ["-f".to_string(), v.to_string()])
        .collect()
}

/// The chart's directory.
fn chart_dir() -> std::path::PathBuf {
    crate::util::root().join("deploy/chart")
}

#[cfg(test)]
mod tests {
    use super::*;

    const CM: &str = "---\nkind: ConfigMap\ndata:\n  config.yaml: |\n    a: 1\n    b:\n      c: 2\n\n    d: 3\n  agents.yaml: |\n    - x\n---\nother: |\n";

    #[test]
    fn a_block_is_cut_at_the_next_key_with_its_indent_removed() {
        assert_eq!(
            config_block(CM, "config.yaml"),
            "a: 1\nb:\n  c: 2\n\nd: 3\n"
        );
        assert_eq!(config_block(CM, "agents.yaml"), "- x\n");
        assert_eq!(config_block(CM, "none.yaml"), "");
    }

    #[test]
    fn a_dropped_section_takes_its_indented_lines_only() {
        let t = "leaf:\n  a: 1\n  b: 2\nname: x\nleafy:\n  z: 1\n";
        assert_eq!(drop_section(t, "leaf"), "name: x\nleafy:\n  z: 1\n");
    }

    #[test]
    fn values_files_become_one_flag_each() {
        assert_eq!(
            values_args("a.yaml,b.yaml"),
            ["-f", "a.yaml", "-f", "b.yaml"]
        );
    }
}
