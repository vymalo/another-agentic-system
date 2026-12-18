//! Compiles the embedded crate set for one target and reports the size of what it builds
//! (ADR 0076 decision 2, epic E5).
//!
//! `ci embed-targets <rust-target-triple>`, from anywhere (the workspace is `orchestrator/`).
//!
//! The set is the one `check embedded-deps` guards: `orch-embed` (the library composition root,
//! on the SQLite store) and `orch-agent-adam` with only its `embedded` feature (the local agent
//! over adam's engine). What is measured is a STATICLIB of each: the `.a` an application links,
//! which holds the crate and every dependency it brings, SQLite included. The crates are rlibs by
//! default, and an rlib is a half-finished object whose size says little about what an
//! application ships. The number is a ceiling: nothing is dead-stripped or stripped yet, which the
//! application's own link does. It changes when a dependency comes or goes, which is what this
//! job is for.
//!
//! - `aarch64-linux-android` needs the Android NDK: `ANDROID_NDK_HOME` (or
//!   `ANDROID_NDK_LATEST_HOME`, which GitHub's ubuntu image sets) names it. The cc crate compiles
//!   SQLite with the NDK's clang; a staticlib is not linked, so no linker is configured.
//! - `*-apple-*` needs a macOS runner (Xcode's SDK for the C compiler).
//!
//! Environment: `CARGO_TARGET_DIR` (optional) where cargo builds; `ANDROID_API` (default 26) the
//! NDK API level. Output: one line per crate on stdout, the same as a table in
//! `$GITHUB_STEP_SUMMARY` when it is set. Exit 0 = every crate built and has a size; exit 1 = a
//! build failed or produced nothing.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, root};

const WORKSPACE: &str = "orchestrator";
const ANDROID: &str = "aarch64-linux-android";

/// One crate of the set: its package, the features it is built with (none = its defaults) and the
/// file name of its library (the crate's name with underscores).
pub struct Spec {
    pub crate_name: &'static str,
    pub features: &'static str,
    pub lib: &'static str,
}

pub const SPECS: [Spec; 2] = [
    Spec {
        crate_name: "orch-embed",
        features: "",
        lib: "liborch_embed.a",
    },
    Spec {
        crate_name: "orch-agent-adam",
        features: "embedded",
        lib: "liborch_agent_adam.a",
    },
];

/// The arguments of the `cargo rustc` that builds a spec as a staticlib instead of the rlib it is
/// by default.
pub fn rustc_args(spec: &Spec, target: &str) -> Vec<String> {
    let mut args: Vec<String> = ["rustc", "-p", spec.crate_name].map(String::from).into();
    if !spec.features.is_empty() {
        args.extend(["--no-default-features", "--features", spec.features].map(String::from));
    }
    args.extend(
        [
            "--lib",
            "--release",
            "--locked",
            "--target",
            target,
            "--crate-type",
            "staticlib",
        ]
        .map(String::from),
    );
    args
}

/// `target_directory` out of `cargo metadata --format-version 1` (a JSON string, read without a
/// JSON parser: the key is unique in that document).
pub fn target_directory(metadata: &str) -> Option<String> {
    let rest = metadata.split("\"target_directory\":\"").nth(1)?;
    let mut out = String::new();
    let mut chars = rest.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => out.push(chars.next()?),
            c => out.push(c),
        }
    }
}

/// `12.3 MiB`, one decimal.
pub fn human(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / 1_048_576.0)
}

/// The NDK's `bin` directory for a host (`darwin-x86_64` on macOS, `linux-x86_64` elsewhere).
pub fn ndk_bin(ndk: &Path, macos: bool) -> PathBuf {
    let host = if macos {
        "darwin-x86_64"
    } else {
        "linux-x86_64"
    };
    ndk.join("toolchains/llvm/prebuilt").join(host).join("bin")
}

fn label(spec: &Spec) -> &str {
    if spec.features.is_empty() {
        "default"
    } else {
        spec.features
    }
}

/// One row of the summary table; `size` is `(human, bytes)` for a crate that built.
pub fn summary_row(spec: &Spec, outcome: Result<(String, u64), &str>) -> String {
    match outcome {
        Ok((human, bytes)) => format!(
            "| `{}` | {} | {human} | {bytes} |\n",
            spec.crate_name,
            label(spec)
        ),
        Err(what) => format!("| `{}` | {} | {what} | |\n", spec.crate_name, label(spec)),
    }
}

fn build_name(spec: &Spec) -> String {
    if spec.features.is_empty() {
        spec.crate_name.to_string()
    } else {
        format!("{} (features: {})", spec.crate_name, spec.features)
    }
}

fn size_name(spec: &Spec) -> String {
    if spec.features.is_empty() {
        spec.crate_name.to_string()
    } else {
        format!("{} ({})", spec.crate_name, spec.features)
    }
}

/// The variables the NDK's clang and ar need for the Android target, and the PATH with its `bin`.
fn android_env() -> Result<Vec<(String, OsString)>> {
    let ndk = std::env::var("ANDROID_NDK_HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("ANDROID_NDK_LATEST_HOME").ok())
        .unwrap_or_default();
    if ndk.is_empty() || !Path::new(&ndk).is_dir() {
        eprintln!("::error::{ANDROID} needs the Android NDK: set ANDROID_NDK_HOME.");
        bail!("no Android NDK");
    }
    let bin = ndk_bin(Path::new(&ndk), cfg!(target_os = "macos"));
    if !bin.join("llvm-ar").is_file() {
        eprintln!("::error::no NDK toolchain at {}.", bin.display());
        bail!("no NDK toolchain");
    }
    let api = std::env::var("ANDROID_API")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "26".to_string());
    let mut paths = vec![bin.clone()];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    Ok(vec![
        ("PATH".into(), std::env::join_paths(paths)?),
        (
            "CC_aarch64_linux_android".into(),
            bin.join(format!("aarch64-linux-android{api}-clang")).into(),
        ),
        (
            "AR_aarch64_linux_android".into(),
            bin.join("llvm-ar").into(),
        ),
    ])
}

fn with_env(mut cmd: Cmd, env: &[(String, OsString)]) -> Cmd {
    for (k, v) in env {
        cmd = cmd.env(k, v);
    }
    cmd
}

pub fn run(target: &str) -> Result<()> {
    let workspace = root().join(WORKSPACE);
    if !workspace.is_dir() {
        eprintln!("::error::{WORKSPACE} does not exist; run this from the repository root.");
        bail!("no {WORKSPACE}");
    }

    // The pinned toolchain's own file (orchestrator/rust-toolchain.toml) decides the version, so
    // the target is added from inside the workspace: added from the repository root it would go
    // to another toolchain than cargo's.
    let (code, _) = Cmd::new("rustup")
        .dir(&workspace)
        .args(["target", "add", target])
        .output_code()?;
    if code != 0 {
        bail!("rustup target add {target} failed (exit {code})");
    }

    let env = if target == ANDROID {
        android_env()?
    } else {
        Vec::new()
    };

    // `cargo metadata` knows where the build lands; asking it keeps this job free of a guess
    // about CARGO_TARGET_DIR.
    let (_, metadata) = with_env(
        Cmd::new("cargo").dir(&workspace).args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--locked",
        ]),
        &env,
    )
    .probe()?;
    let Some(target_dir) = target_directory(&metadata) else {
        eprintln!("::error::cargo metadata could not say where the build lands.");
        bail!("no target directory");
    };

    let mut summary = format!(
        "### Embedded set for `{target}`\n\n| Crate | Features | Staticlib | Bytes |\n|---|---|---|---|\n"
    );
    let mut failed = false;
    for spec in &SPECS {
        println!("building {} for {target}", build_name(spec));
        let code = with_env(
            Cmd::new("cargo")
                .dir(&workspace)
                .args(rustc_args(spec, target)),
            &env,
        )
        .status()?;
        if code != 0 {
            println!("::error::{} does not build for {target}.", spec.crate_name);
            summary.push_str(&summary_row(spec, Err("build failed")));
            failed = true;
            continue;
        }
        let file = Path::new(&target_dir)
            .join(target)
            .join("release")
            .join(spec.lib);
        let Some(meta) = std::fs::metadata(&file).ok().filter(|m| m.is_file()) else {
            println!(
                "::error::{} built for {target} but {} is not there.",
                spec.crate_name,
                file.display()
            );
            summary.push_str(&summary_row(spec, Err("missing")));
            failed = true;
            continue;
        };
        let bytes = meta.len();
        let human = human(bytes);
        println!(
            "size: {} {target} staticlib {bytes} bytes ({human})",
            size_name(spec)
        );
        summary.push_str(&summary_row(spec, Ok((human, bytes))));
    }
    summary.push_str(
        "\nA release staticlib: the crate and all its dependencies, before the application's link strips and dead-strips it.\n",
    );
    if let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|p| !p.is_empty()) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("open {}", Path::new(&path).display()))?;
        f.write_all(summary.as_bytes())?;
    }
    if failed {
        bail!("a crate of the embedded set did not build for {target}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embed_crate_builds_with_its_defaults() {
        assert_eq!(
            rustc_args(&SPECS[0], "aarch64-apple-ios").join(" "),
            "rustc -p orch-embed --lib --release --locked --target aarch64-apple-ios --crate-type staticlib"
        );
    }

    #[test]
    fn the_adam_agent_builds_with_only_its_embedded_feature() {
        assert_eq!(
            rustc_args(&SPECS[1], ANDROID).join(" "),
            "rustc -p orch-agent-adam --no-default-features --features embedded --lib --release --locked --target aarch64-linux-android --crate-type staticlib"
        );
    }

    #[test]
    fn the_target_directory_is_read_from_cargo_metadata() {
        let json = r#"{"packages":[],"target_directory":"/work/orchestrator/target","version":1}"#;
        assert_eq!(
            target_directory(json).as_deref(),
            Some("/work/orchestrator/target")
        );
        let escaped = r#"{"target_directory":"C:\\build\\t \"x\"","version":1}"#;
        assert_eq!(
            target_directory(escaped).as_deref(),
            Some(r#"C:\build\t "x""#)
        );
        assert_eq!(target_directory("{}"), None);
        assert_eq!(target_directory(r#"{"target_directory":"cut"#), None);
        assert_eq!(target_directory(""), None);
    }

    #[test]
    fn a_size_is_shown_in_mebibytes_with_one_decimal() {
        assert_eq!(human(0), "0.0 MiB");
        assert_eq!(human(1_048_576), "1.0 MiB");
        assert_eq!(human(15_728_640), "15.0 MiB");
        assert_eq!(human(1_572_864), "1.5 MiB");
    }

    #[test]
    fn the_ndk_bin_follows_the_host() {
        assert_eq!(
            ndk_bin(Path::new("/ndk"), false),
            Path::new("/ndk/toolchains/llvm/prebuilt/linux-x86_64/bin")
        );
        assert_eq!(
            ndk_bin(Path::new("/ndk"), true),
            Path::new("/ndk/toolchains/llvm/prebuilt/darwin-x86_64/bin")
        );
    }

    #[test]
    fn the_summary_rows_match_the_table() {
        assert_eq!(
            summary_row(&SPECS[0], Ok(("1.5 MiB".into(), 1_572_864))),
            "| `orch-embed` | default | 1.5 MiB | 1572864 |\n"
        );
        assert_eq!(
            summary_row(&SPECS[1], Err("build failed")),
            "| `orch-agent-adam` | embedded | build failed | |\n"
        );
    }

    #[test]
    fn the_log_names_a_crate_with_its_features() {
        assert_eq!(build_name(&SPECS[0]), "orch-embed");
        assert_eq!(
            build_name(&SPECS[1]),
            "orch-agent-adam (features: embedded)"
        );
        assert_eq!(size_name(&SPECS[1]), "orch-agent-adam (embedded)");
    }
}
