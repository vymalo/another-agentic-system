//! `ci screens [check|write|update]`: generates the screenshots of `web/e2e/__screens__/` in
//! web/Dockerfile's `screens` target and compares them with the committed set.
//!
//! * `check` (default): exit 1 when a still is missing or new, has other dimensions, or has more
//!   than 0.1 % (the default) of its pixels beyond 8/255.
//! * `write`: rewrites the committed set from the image.
//! * `update`: changes the committed set by only the stills beyond the bound, the new ones and the
//!   dropped ones (`web/scripts/screens-select.sh`; `SCREENS_REPORT=<file>` gets one line per still
//!   touched).
//!
//! `SCREENS_KEEP=<dir>` keeps a copy of what the image drew, for CI to upload when the comparison
//! fails (the committed set is still only ever written by `write` and `update`). The comparison
//! runs in the same image (ImageMagick is there, never rely on the host's).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::util::{Cmd, TempDir, pass_on, refuse, root};

const IMAGE: &str = "web-screens";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Check,
    Write,
    Update,
}

pub fn parse_mode(mode: &str) -> Result<Mode> {
    match mode {
        "check" => Ok(Mode::Check),
        "write" => Ok(Mode::Write),
        "update" => Ok(Mode::Update),
        other => refuse!("unknown mode '{other}': check, write or update"),
    }
}

/// The `.png` files of a directory, by name.
fn pngs(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("read {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    files.sort();
    Ok(files)
}

fn copy_all(from: &Path, to: &Path) -> Result<usize> {
    let files = pngs(from)?;
    for f in &files {
        let name = f.file_name().context("a file has a name")?;
        fs::copy(f, to.join(name)).with_context(|| format!("copy {}", f.display()))?;
    }
    Ok(files.len())
}

fn must(code: i32, what: &str) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        bail!("{what} failed (exit {code})")
    }
}

pub fn run(mode: &str) -> Result<()> {
    let mode = parse_mode(mode)?;
    let repo = root();
    let out = TempDir::new("screens")?;
    must(
        Cmd::new("docker")
            .args(["build", "-f"])
            .arg(repo.join("web/Dockerfile"))
            .args(["--target", "screens", "-t", IMAGE])
            .arg(&repo)
            .status()?,
        "docker build",
    )?;
    crate::util::chmod_tree(out.path(), 0o777, false);
    must(
        Cmd::new("docker")
            .args(["run", "--rm", "-v"])
            .arg(format!("{}:/app/web/e2e/__screens__", out.path().display()))
            .arg(IMAGE)
            .status()?,
        "docker run",
    )?;
    let committed = repo.join("web/e2e/__screens__");
    if let Some(keep) = std::env::var_os("SCREENS_KEEP").filter(|k| !k.is_empty()) {
        let keep = PathBuf::from(keep);
        fs::create_dir_all(&keep)?;
        copy_all(out.path(), &keep)?;
    }
    match mode {
        Mode::Write => {
            let n = copy_all(out.path(), &committed)?;
            println!("wrote {n} images");
            Ok(())
        }
        Mode::Update => {
            let report = std::env::var("SCREENS_REPORT")
                .ok()
                .filter(|r| !r.is_empty())
                .unwrap_or_else(|| "/dev/null".into());
            must(
                Cmd::new("sh")
                    .env("SCREENS_IMAGE", IMAGE)
                    .arg(repo.join("web/scripts/screens-select.sh"))
                    .arg(out.path())
                    .arg(&committed)
                    .arg(report)
                    .status()?,
                "screens-select.sh",
            )
        }
        Mode::Check => pass_on(
            Cmd::new("docker")
                .args(["run", "--rm", "-v"])
                .arg(format!("{}:/generated:ro", out.path().display()))
                .arg("-v")
                .arg(format!("{}:/committed:ro", committed.display()))
                .args([
                    "--entrypoint",
                    "sh",
                    IMAGE,
                    "scripts/screens-compare.sh",
                    "/generated",
                    "/committed",
                ])
                .status()?,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::Refused;

    #[test]
    fn a_mode_is_one_of_three() {
        assert_eq!(parse_mode("check").unwrap(), Mode::Check);
        assert_eq!(parse_mode("write").unwrap(), Mode::Write);
        assert_eq!(parse_mode("update").unwrap(), Mode::Update);
        let err = parse_mode("nope").unwrap_err();
        assert!(err.downcast_ref::<Refused>().is_some());
    }

    #[test]
    fn only_the_png_files_are_copied() {
        let from = crate::util::scratch("screens-from");
        let to = crate::util::scratch("screens-to");
        fs::write(from.join("a.png"), b"1").unwrap();
        fs::write(from.join("b.png"), b"2").unwrap();
        fs::write(from.join("notes.txt"), b"3").unwrap();
        assert_eq!(copy_all(&from, &to).unwrap(), 2);
        assert!(to.join("a.png").is_file() && !to.join("notes.txt").exists());
    }
}
