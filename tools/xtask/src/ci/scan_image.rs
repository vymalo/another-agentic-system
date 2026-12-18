//! The image scan CI runs: Trivy on a built image, before it is tagged or signed. A fixable HIGH
//! or CRITICAL finding fails it.
//!
//! - `ci scan-image IMAGE.tar`: an image saved with `docker save`
//! - `ci scan-image REF`: an image Trivy can pull anonymously, for example a published one
//!
//! Trivy is the pinned release binary, checked against the release's sha256, not a third-party
//! action. The table is printed and, on GitHub Actions, written to the job summary. Change the
//! pin here only: orchestrator.yml, web.yml and searxng-mcp.yml call this job.

use std::io::Write as _;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

use crate::util::Cmd;

pub const TRIVY_VERSION: &str = "0.70.0";
// The sha256 of each archive, from the release's trivy_${TRIVY_VERSION}_checksums.txt.
const SHA256_AMD64: &str = "8b4376d5d6befe5c24d503f10ff136d9e0c49f9127a4279fd110b727929a5aa9";
const SHA256_ARM64: &str = "2f6bb988b553a1bbac6bdd1ce890f5e412439564e17522b88a4541b4f364fc8d";

/// The release asset and its sha256 for an OS and an architecture (`std::env::consts` names).
pub fn asset(os: &str, arch: &str) -> Option<(&'static str, &'static str)> {
    match (os, arch) {
        ("linux", "x86_64") => Some(("Linux-64bit", SHA256_AMD64)),
        ("linux", "aarch64") => Some(("Linux-ARM64", SHA256_ARM64)),
        _ => None,
    }
}

pub fn download_url(asset: &str) -> String {
    format!(
        "https://github.com/aquasecurity/trivy/releases/download/v{TRIVY_VERSION}/trivy_{TRIVY_VERSION}_{asset}.tar.gz"
    )
}

/// True when `trivy --version` printed the pinned release on its first line.
pub fn is_pinned(version_output: &str) -> bool {
    version_output.lines().next() == Some(&format!("Version: {TRIVY_VERSION}"))
}

/// The arguments that say what to scan: `--input` for a saved image, the reference otherwise.
pub fn source_args(target: &str) -> Vec<String> {
    if target.ends_with(".tar") {
        vec!["--input".into(), target.into()]
    } else {
        vec![target.into()]
    }
}

pub fn trivy_args(target: &str, report: &str) -> Vec<String> {
    let mut args: Vec<String> = [
        "image",
        "--skip-version-check",
        "--scanners",
        "vuln",
        "--ignore-unfixed",
        "--severity",
        "HIGH,CRITICAL",
        "--exit-code",
        "1",
        "--format",
        "table",
        "--output",
        report,
    ]
    .map(String::from)
    .into();
    args.extend(source_args(target));
    args
}

fn short_name(target: &str) -> &str {
    target.rsplit('/').next().unwrap_or(target)
}

/// The job summary: the heading, the verdict and the table.
pub fn summary(target: &str, status: i32, report: &str) -> String {
    let verdict = if status == 0 {
        "None found.".to_string()
    } else {
        format!("The scan failed (exit {status}).")
    };
    format!(
        "### Trivy {TRIVY_VERSION}: fixable HIGH and CRITICAL vulnerabilities in {}\n\n{verdict}\n\n```text\n{report}```\n",
        short_name(target)
    )
}

/// The first field of `sha256sum`'s output.
pub fn sha256_of(output: &str) -> &str {
    output.split_whitespace().next().unwrap_or("")
}

/// The path of a Trivy binary that is the pinned release: the one on PATH, else a download.
fn trivy() -> Result<String> {
    let on_path = Cmd::new("trivy").arg("--version").probe();
    if let Ok((0, out)) = on_path
        && is_pinned(&out)
    {
        return Ok("trivy".into());
    }
    let Some((asset, sha)) = asset(std::env::consts::OS, std::env::consts::ARCH) else {
        bail!("Install Trivy {TRIVY_VERSION} (https://trivy.dev), or run this on Linux.");
    };
    let base = std::env::var_os("RUNNER_TEMP")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("TMPDIR").filter(|v| !v.is_empty()))
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    let dir = base.join(format!("trivy-{TRIVY_VERSION}"));
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let archive = dir.join("trivy.tar.gz");
    println!("==> Install Trivy {TRIVY_VERSION}");
    let code = Cmd::new("curl")
        .args(["-sSfL", "-o"])
        .arg(&archive)
        .arg(download_url(asset))
        .status()?;
    if code != 0 {
        bail!("curl could not download Trivy {TRIVY_VERSION} (exit {code})");
    }
    let (_, out) = Cmd::new("sha256sum").arg(&archive).output_code()?;
    if sha256_of(&out) != sha {
        bail!(
            "the Trivy archive does not match its sha256 (wanted {sha}, got {:?})",
            sha256_of(&out)
        );
    }
    let code = Cmd::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&dir)
        .arg("trivy")
        .status()?;
    if code != 0 {
        bail!("tar could not unpack Trivy (exit {code})");
    }
    Ok(dir.join("trivy").to_string_lossy().into_owned())
}

pub fn run(target: &str) -> Result<()> {
    let trivy = trivy()?;
    println!(
        "==> Trivy: fixable HIGH and CRITICAL vulnerabilities in {}",
        short_name(target)
    );
    let report = std::env::temp_dir().join(format!("trivy-report-{}", std::process::id()));
    let status = Cmd::new(&trivy)
        .args(trivy_args(target, &report.to_string_lossy()))
        .status()?;
    let text = std::fs::read_to_string(&report).unwrap_or_default();
    let _ = std::fs::remove_file(&report);
    print!("{text}");
    if let Some(path) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|p| !p.is_empty()) {
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .context("open the job summary")?;
        f.write_all(summary(target, status, &text).as_bytes())?;
    }
    if status != 0 {
        // Trivy's own exit code, as the script exited with it.
        std::process::exit(status);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_asset_follows_the_machine() {
        assert_eq!(
            asset("linux", "x86_64"),
            Some(("Linux-64bit", SHA256_AMD64))
        );
        assert_eq!(
            asset("linux", "aarch64"),
            Some(("Linux-ARM64", SHA256_ARM64))
        );
        assert_eq!(asset("macos", "aarch64"), None);
        assert_eq!(asset("linux", "riscv64"), None);
    }

    #[test]
    fn the_download_is_the_pinned_release() {
        assert_eq!(
            download_url("Linux-64bit"),
            "https://github.com/aquasecurity/trivy/releases/download/v0.70.0/trivy_0.70.0_Linux-64bit.tar.gz"
        );
    }

    #[test]
    fn only_the_pinned_version_is_reused() {
        assert!(is_pinned(
            "Version: 0.70.0\nVulnerability DB:\n  Version: 2\n"
        ));
        assert!(!is_pinned("Version: 0.69.3\n"));
        assert!(!is_pinned("Version: 0.70.01\n"));
        assert!(!is_pinned(""));
    }

    #[test]
    fn a_tar_is_scanned_as_an_input_and_a_reference_as_it_is() {
        assert_eq!(source_args("/tmp/image.tar"), ["--input", "/tmp/image.tar"]);
        assert_eq!(
            source_args("ghcr.io/o/i:sha-abc1234"),
            ["ghcr.io/o/i:sha-abc1234"]
        );
    }

    #[test]
    fn a_fixable_high_or_critical_finding_fails_the_scan() {
        let args = trivy_args("/t/image.tar", "/t/report").join(" ");
        assert_eq!(
            args,
            "image --skip-version-check --scanners vuln --ignore-unfixed --severity HIGH,CRITICAL --exit-code 1 --format table --output /t/report --input /t/image.tar"
        );
    }

    #[test]
    fn the_summary_names_the_image_and_the_verdict() {
        let ok = summary("/runner/tmp/image.tar", 0, "table\n");
        assert_eq!(
            ok,
            "### Trivy 0.70.0: fixable HIGH and CRITICAL vulnerabilities in image.tar\n\nNone found.\n\n```text\ntable\n```\n"
        );
        assert!(summary("ref", 1, "x\n").contains("The scan failed (exit 1)."));
    }

    #[test]
    fn the_checksum_is_the_first_field() {
        assert_eq!(sha256_of("abc123  /tmp/trivy.tar.gz\n"), "abc123");
        assert_eq!(sha256_of(""), "");
    }
}
